export interface ToolGuide {
  what: string;
  steps: string[];
  tips: string[];
}

export const toolGuides: Record<string, ToolGuide> = {
  // Vidéo
  'video.compress': {
    what: 'Réduit fortement le poids d’une ou plusieurs vidéos en utilisant votre carte graphique (NVIDIA NVENC / AMD AMF / Intel QSV) et l’encodage H.264 ou HEVC (H.265).',
    steps: [
      'Glissez 1 ou plusieurs vidéos dans la zone dédiée (aucune limite de taille).',
      'Choisissez Codec (HEVC = ~35% plus léger, H.264 = compatibilité maximale), Résolution (ex: 720p) et CRF.',
      'Cliquez sur Compresser : vos vidéos sont traitées en parallèle et remplacent l’original si l’option est cochée.',
    ],
    tips: [
      'Si votre PC possède une carte RTX/GTX NVIDIA ou AMD Radeon, elle est détectée automatiquement dès l’ouverture.',
    ],
  },
  'video.convert': {
    what: 'Convertit le format conteneur de vos vidéos (MP4, WebM, MKV, MOV) sur un ou plusieurs fichiers en même temps.',
    steps: [
      'Déposez vos vidéos sources.',
      'Sélectionnez le format cible (ex: MP4) et la concurrence parallèle (1 à 4).',
      'Cliquez sur Convertir.',
    ],
    tips: ['Vous pouvez cocher « Remplacer directement » pour supprimer les anciens fichiers après conversion réussie.'],
  },
  'video.trim': {
    what: 'Découpe un extrait précis de vos vidéos (par défaut en coupe instantanée sans perte ni ré-encodage).',
    steps: [
      'Déposez votre ou vos vidéos.',
      'Indiquez le moment de Début (en secondes) et la Durée (0 = jusqu’à la fin).',
      'Cliquez sur Découper.',
    ],
    tips: ['Le mode « Coupe instantanée (-c copy) » découpe même une vidéo de 2 Go en quelques secondes.'],
  },
  'video.resize': {
    what: 'Redimensionne vos vidéos en 1080p, 720p, 480p ou 360p avec accélération GPU.',
    steps: [
      'Sélectionnez une ou plusieurs vidéos.',
      'Choisissez la hauteur cible (720p recommandé pour le web) et le codec.',
      'Validez l’exécution.',
    ],
    tips: ['La largeur est calculée automatiquement pour ne jamais déformer l’image.'],
  },
  'video.gif': {
    what: 'Transforme un extrait vidéo en GIF animé net grâce à une palette 2 passes dédiée.',
    steps: [
      'Importez votre vidéo.',
      'Réglez les FPS (12 recommandé), la hauteur et la plage Début / Durée.',
      'Cliquez sur Créer GIF.',
    ],
    tips: ['Limitez la durée à 5–15 secondes et 480p pour garder un GIF léger.'],
  },
  'video.frames': {
    what: 'Extrait les images individuelles (PNG) d’une ou plusieurs vidéos selon le nombre d’images/seconde.',
    steps: [
      'Ajoutez une ou plusieurs vidéos.',
      'Indiquez combien d’images extraire par seconde (FPS) puis choisissez le dossier de sortie.',
    ],
    tips: ['Avec 1 FPS, une vidéo de 30s génère 30 images PNG nettes.'],
  },
  'video.extract_audio': {
    what: 'Récupère uniquement la bande son MP3 d’une ou plusieurs vidéos en parallèle.',
    steps: [
      'Glissez vos vidéos.',
      'Cliquez sur Extraire Audio pour obtenir vos pistes MP3.',
    ],
    tips: ['Pratique pour isoler la voix d’une conférence ou d’un enregistrement.'],
  },
  'video.merge': {
    what: 'Assemble plusieurs vidéos à la suite en flux direct sans perte (ou ré-encodage GPU unifié si formats mixtes).',
    steps: [
      'Ajoutez 2 vidéos ou plus et ordonnez-les avec ↑ / ↓.',
      'Laissez le flux direct activé si elles proviennent de la même source, sinon passez en ré-encodage unifié.',
    ],
    tips: ['Le flux direct assemble 2 Go de vidéo en quelques secondes.'],
  },
  'video.mute': {
    what: 'Supprime instantanément la piste audio d’une ou plusieurs vidéos sans toucher à l’image (-c:v copy -an).',
    steps: [
      'Déposez vos vidéos (une ou plusieurs).',
      'Cliquez sur Valider : la piste sonore est retirée sans aucune perte de qualité visuelle.',
    ],
    tips: ['Traitement quasi instantané grâce à la copie directe du flux vidéo.'],
  },
  'video.enhance': {
    what: 'Désentrelace (yadif), réduit le grain léger et normalise automatiquement le volume audio (EBU R128) avec GPU.',
    steps: [
      'Importez vos vidéos à améliorer.',
      'Choisissez le codec (H.264/HEVC) et l’accélération GPU puis lancez.',
    ],
    tips: ['Idéal pour nettoyer des captures d’écran anciennes ou harmoniser le volume sonore.'],
  },
  'video.subtitles': {
    what: 'Extrait la piste de sous-titres embarquée dans un fichier MKV ou MP4 vers un fichier texte SRT ou WebVTT.',
    steps: [
      'Importez vos vidéos contenant des sous-titres.',
      'Sélectionnez SRT ou WebVTT puis validez.',
    ],
    tips: ['Compatible multi-vidéos en parallèle.'],
  },
  'video.edit': {
    what: 'Recadrez (16:9, 9:16 Vertical, 1:1, 4:3), pivotez à 90°/180°/270°, inversez (miroir H/V) ou ajustez la vitesse (0.5×–2×) avec accélération GPU.',
    steps: [
      'Glissez une ou plusieurs vidéos.',
      'Choisissez le recadrage, la rotation/miroir et la vitesse voulue puis lancez.',
    ],
    tips: ['Le format 9:16 Vertical adapte automatiquement une vidéo horizontale pour TikTok/Shorts/Reels.'],
  },

  // Audio
  'audio.convert': {
    what: 'Convertissez MP3, WAV, OGG, FLAC, M4A, AAC et Opus entre eux localement.',
    steps: [
      'Glissez votre fichier audio ou vidéo source.',
      'Choisissez le format de sortie et le bitrate.',
      'Cliquez sur Convertir.',
    ],
    tips: ['FLAC et WAV conservent la qualité originale sans perte ; MP3/AAC réduisent la taille.'],
  },
  'audio.trim': {
    what: 'Découpez un extrait audio précis en indiquant le début et la durée en secondes.',
    steps: [
      'Déposez votre piste audio.',
      'Saisissez Début (s) et Durée (s) puis le format de sortie.',
      'Cliquez sur Découper.',
    ],
    tips: ['Laissez Durée à 0 pour conserver jusqu’à la fin du morceau.'],
  },
  'audio.effects': {
    what: 'Ajustez le volume, accélérez/ralentissez la vitesse (atempo), normalisez (EBU R128) ou inversez l’audio.',
    steps: [
      'Importez votre fichier audio.',
      'Réglez le multiplicateur de volume, la vitesse et les options de normalisation ou d’inversion.',
      'Cliquez sur Appliquer.',
    ],
    tips: ['La normalisation EBU R128 harmonise le volume sonore aux standards broadcast.'],
  },
  'audio.merge': {
    what: 'Assemblez plusieurs fichiers audio bout à bout dans un seul fichier.',
    steps: [
      'Ajoutez 2 fichiers audio ou plus dans l’ordre désiré (flèches ↑/↓).',
      'Choisissez le format de sortie et cliquez sur Fusionner.',
    ],
    tips: ['Les fichiers originaux restent intacts.'],
  },

  // PDF
  'merge.studio': {
    what: 'Studio visuel d’organisation et de fusion multi-médias (Images → PDF, Fusion d’images verticale/horizontale/grille, Fusion PDF, Fusion Vidéo et Audio).',
    steps: [
      'Choisissez le type de fusion (ex : Images → PDF 1–10) puis glissez tous vos fichiers.',
      'Cliquez sur « Trier 1 → 10 » ou glissez les cartes pour définir l’ordre, pivotez (+90°) et donnez un nom/titre à chaque page.',
      'Vérifiez l’Aperçu 1ère Page à droite, nommez le fichier final et cliquez sur Créer / Fusionner.',
    ],
    tips: ['Le tri naturel 1 → 10 garantit que « 2.png » passe toujours avant « 10.png ».'],
  },
  'pdf.convert': {
    what: 'Point d’entrée universel regroupant toutes les conversions bidirectionnelles PDF ↔ Images (JPEG, PNG, WebP, TIFF, BMP, SVG), Bureautique (Word, Excel, PowerPoint, CSV), Web/Ebook (HTML, EPUB, RTF, JSON, Markdown, TXT) et Archivage (PDF/A).',
    steps: [
      'Choisissez le sens : « PDF → Autres formats » ou « Autres formats → PDF ».',
      'Sélectionnez la tuile du format voulu puis déposez votre fichier.',
      'Ajustez DPI / mise en page A4 / moteur et cliquez sur Convertir.',
    ],
    tips: ['La quasi-totalité des formats fonctionnent 100% en natif Rust sans LibreOffice ni Ghostscript.'],
  },
  'pdf.merge': {
    what: 'Assemble plusieurs fichiers PDF en un seul document dans l’ordre exact affiché dans la liste.',
    steps: [
      'Glissez vos PDF dans la zone ci-dessous.',
      'Réordonnez-les avec ↑ / ↓ puis cliquez sur Fusionner.',
    ],
    tips: ['Les fichiers originaux ne sont jamais modifiés lors d’une fusion.'],
  },
  'pdf.split': {
    what: 'Découpe un document PDF page par page ou extrait uniquement les pages choisies (ex: 1-3, 7).',
    steps: [
      'Sélectionnez un PDF.',
      'Choisissez « 1 PDF par page » ou « Extraire la sélection » et précisez les pages.',
    ],
    tips: ['Exemples : « all », « 1-5 », « 1, 4, 8-10 ».'],
  },
  'pdf.organize': {
    what: 'Supprimez des pages, changez leur ordre, pivotez à 90° ou rognez les bordures sur vignettes.',
    steps: [
      'Importez votre PDF : les miniatures s’affichent automatiquement.',
      'Réordonnez, pivotez ou supprimez les pages puis validez.',
    ],
    tips: ['28 pt de rognage ≈ 1 cm sur chaque bord.'],
  },
  'pdf.compress': {
    what: 'Réduit la taille d’un PDF en compressant les flux internes (FlateDecode) et en purgeant les objets inutiles.',
    steps: [
      'Déposez votre PDF et consultez le gain estimé.',
      'Cliquez sur Compresser (ou cochez Remplacer directement).',
    ],
    tips: ['Aucun contenu visuel n’est dégradé.'],
  },
  'pdf.to_images': {
    what: 'Convertit chaque page d’un PDF en image PNG, JPEG, WebP, TIFF, BMP ou SVG haute netteté.',
    steps: [
      'Choisissez le PDF, le format cible et les DPI (150 écran, 300 impression).',
      'Sélectionnez le dossier de destination.',
    ],
    tips: ['Rendu natif Rust sans logiciel externe.'],
  },
  'pdf.from_images': {
    what: 'Assemble une ou plusieurs images (JPEG, PNG, WebP, TIFF, BMP) en un document PDF mis en page.',
    steps: [
      'Ajoutez vos images dans l’ordre voulu.',
      'Choisissez A4, US Letter ou ajusté à l’image.',
    ],
    tips: ['Parfait pour regrouper des photos, JPEG ou scans TIFF en un PDF propre.'],
  },
  'pdf.watermark': {
    what: 'Ajoute des numéros de page, un texte filigrane en diagonale ou un tampon image.',
    steps: [
      'Sélectionnez le PDF et activez numéros / filigrane / logo.',
      'Validez vers un nouveau fichier ou en remplacement direct.',
    ],
    tips: ['Laissez le filigrane vide pour numéroter uniquement.'],
  },
  'pdf.security': {
    what: 'Chiffre un PDF en AES-128 par mot de passe (avec contrôle impression/copie) ou le déverrouille.',
    steps: [
      'Choisissez Protéger (AES-128) ou Déverrouiller.',
      'Saisissez le mot de passe et validez.',
    ],
    tips: ['Conservez précieusement le mot de passe : aucun contournement n’est possible.'],
  },
  'pdf.redact': {
    what: 'Supprime physiquement des mots sensibles des flux PDF et purge métadonnées, commentaires et scripts.',
    steps: [
      'Listez un mot/référence par ligne (IBAN, e-mail, nom...).',
      'Validez pour effacer définitivement ces chaînes du fichier.',
    ],
    tips: ['Les chaînes supprimées deviennent irrécupérables même par copier-coller.'],
  },
  'pdf.sign': {
    what: 'Dessinez votre signature manuscrite et apposez-la avec date et empreinte SHA-256.',
    steps: [
      'Saisissez votre nom et tracez votre signature dans le pavé blanc.',
      'Choisissez l’emplacement et validez.',
    ],
    tips: ['L’empreinte SHA-256 certifie l’intégrité du document au moment de la signature.'],
  },
  'pdf.metadata': {
    what: 'Lit, modifie ou efface entièrement les métadonnées (Titre, Auteur, Sujet, Mots-clés, XMP).',
    steps: [
      'Importez votre PDF pour afficher ses propriétés.',
      'Modifiez les champs ou cochez « Purger toutes les métadonnées » puis validez.',
    ],
    tips: ['Utile pour anonymiser un document avant partage.'],
  },
  'pdf.export_text': {
    what: 'Extrait le texte d’un PDF vers TXT, Markdown (.md), HTML, JSON, RTF ou CSV.',
    steps: [
      'Sélectionnez le PDF, le format de sortie et les pages.',
      'Cliquez sur Exporter le texte.',
    ],
    tips: ['Un aperçu du texte extrait s’affiche directement sous le bouton.'],
  },
  'pdf.extract_images': {
    what: 'Extrait toutes les images embarquées dans les pages d’un fichier PDF.',
    steps: [
      'Sélectionnez le PDF.',
      'Cliquez sur Extraire les images et choisissez le dossier cible.',
    ],
    tips: ['Conserve la qualité d’origine des images stockées dans le PDF.'],
  },
  'pdf.compare': {
    what: 'Compare deux fichiers PDF page par page (texte + rendu visuel pixel par pixel) en 100% natif Rust.',
    steps: [
      'Sélectionnez le PDF A (référence) et le PDF B (comparé).',
      'Cliquez sur Comparer pour obtenir le taux de similarité et les pages modifiées.',
    ],
    tips: ['Aucun logiciel externe requis — fonctionne hors-ligne via lopdf et hayro.'],
  },

  // Images
  'image.convert': {
    what: 'Convertit vos images entre WebP, PNG, JPEG, BMP et TIFF tout en contrôlant la compression.',
    steps: [
      'Déposez une image pour voir le poids estimé.',
      'Choisissez le format cible et la qualité puis validez.',
    ],
    tips: ['WebP offre souvent un poids 2 à 3× plus faible pour le web.'],
  },
  'image.resize': {
    what: 'Redimensionne, pivote (90°/180°/270°) et inverse (miroir H/V) vos images avec rééchantillonnage Lanczos3.',
    steps: [
      'Glissez votre image.',
      'Indiquez la largeur/hauteur ou la rotation puis validez.',
    ],
    tips: ['Ne remplir que la largeur permet de garder automatiquement le bon ratio.'],
  },
  'image.filters': {
    what: 'Appliquez filtres (Sépia, N&B, Négatif, Flou) et ajustez luminosité, contraste, saturation et netteté.',
    steps: [
      'Importez une image.',
      'Réglez les curseurs visuels puis enregistrez.',
    ],
    tips: ['Compatible avec le remplacement direct sécurisé.'],
  },
  'image.collage': {
    what: 'Assemble plusieurs images en une grille régulière ou planche contact.',
    steps: [
      'Ajoutez vos images dans l’ordre.',
      'Définissez colonnes, taille des vignettes et espacement.',
    ],
    tips: ['L’aperçu affiche la taille exacte en pixels de la grille finale.'],
  },
  'image.remove_bg': {
    what: 'Supprime l’arrière-plan uni d’une image en PNG transparent (détourage connecté depuis les bords).',
    steps: [
      'Sélectionnez votre image.',
      'Ajustez la tolérance et cliquez sur Détourer le fond.',
    ],
    tips: ['L’algorithme BFS préserve les zones claires à l’intérieur du sujet.'],
  },
  'image.ocr': {
    what: 'Lit et extrait le texte d’une image ou capture d’écran via Tesseract OCR.',
    steps: [
      'Importez une image contenant du texte.',
      'Vérifiez la langue (ex: fra+eng) et cliquez sur Lancer OCR.',
    ],
    tips: ['Nécessite Tesseract OCR installé dans le système ou configuré dans Paramètres.'],
  },

  // Batch, Office, LaTeX, Projets
  'batch.queue': {
    what: 'Traite toute une série de fichiers (Vidéos GPU/720p, PDF, Images, Audio) en une seule opération.',
    steps: [
      'Choisissez le type de lot et glissez vos fichiers.',
      'Réglez les options communes et lancez le traitement.',
    ],
    tips: ['Vous pouvez remplacer chaque fichier directement ou exporter dans un dossier.'],
  },
  'office.csv': {
    what: 'Convertit des tableaux CSV en PDF formaté ou extrait des données tabulaires PDF vers CSV.',
    steps: ['Choisissez le sens (CSV → PDF ou PDF → CSV) et sélectionnez votre fichier.'],
    tips: ['100% natif Rust, sans LibreOffice requis.'],
  },
  'office.markdown': {
    what: 'Convertit des fichiers Markdown (.md), HTML (.html), EPUB (.epub), RTF (.rtf), JSON ou texte (.txt) en document PDF structuré.',
    steps: ['Sélectionnez votre format source, déposez le fichier et lancez la conversion.'],
    tips: ['100% natif Rust — titres, encodage français et pagination A4 automatiques.'],
  },
  'office.suite': {
    what: 'Convertit Word, Excel, PowerPoint, EPUB, HTML, RTF et JSON ↔ PDF en choisissant le moteur (Natif Rust, Visuel, OCR ou LibreOffice).',
    steps: [
      'Sélectionnez le sens de conversion et le moteur souhaité.',
      'Importez le fichier puis validez.',
    ],
    tips: ['PDF ↔ Word (DOCX), Excel (XLSX/ODS), PowerPoint (PPTX/ODP), EPUB, HTML et RTF fonctionnent sans LibreOffice.'],
  },
  'office.pdfa': {
    what: 'Normalise un PDF standard vers le format d’archivage long terme PDF/A-2b.',
    steps: ['Importez un PDF et lancez la normalisation Ghostscript.'],
    tips: ['Nécessite Ghostscript (gs) sur la machine.'],
  },
  'latex.studio': {
    what: 'Éditeur LaTeX avec coloration syntaxique, 12 modèles, aperçu structuré et compilation PDF.',
    steps: ['Choisissez un modèle ou rédigez, puis compilez en PDF via Tectonic/MiKTeX.'],
    tips: ['Sauvegardez avec historique des versions dans Mes Projets.'],
  },
  'storage.zip_extract': {
    what: 'Extrait des archives .zip volumineuses en tronquant progressivement le fichier source sur disque au fil du décompactage avant suppression finale, limitant l’occupation maximale à la taille extraite.',
    steps: [
      'Sélectionnez votre archive .zip pour analyser son volume compressé, son volume décompressé et la capacité disque disponible.',
      'Comparez l’empreinte disque requise (extraction standard vs extraction progressive économe en stockage), puis lancez la décompression.',
    ],
    tips: [
      'Conçu pour les volumes SSD à faible marge libre : l’archive source étant consommée et tronquée à mesure que les fichiers sont écrits, l’espace libre requis correspond uniquement aux données extraites.',
    ],
  },
  'projects.workspace': {
    what: 'Organise vos documents LaTeX et pièces jointes en projets locaux dans SQLite.',
    steps: ['Créez un projet, éditez, créez des instantanés versionnés et joignez des fichiers.'],
    tips: ['Déduplication SHA-256 automatique pour économiser l’espace disque.'],
  },
};
