# Feuille de route (Roadmap) — RustPDF Studio

Cette feuille de route suit l’évolution modulaire de **RustPDF Studio** en priorisant la fiabilité locale, la sûreté mémoire, l’exécution hors ligne et la transparence des moteurs.

---

## v0.1.0 — Socle complet & Suite multi-domaines *(Accompli)*
- **Fondation Tauri 2 + Svelte 5 + SQLite** : démarrage rapide sans chargement des moteurs lourds, registre de modules paresseux (`ModuleRegistry` + `import()` Vite), file de tâches bornée (`Semaphore` + `CancelToken`), thème sombre *Darkroom Precision Studio* & thème clair *Archival Paper*, palette globale `Ctrl+K`.
- **PDF natif Rust (`lopdf` + `hayro`)** : fusion, division/extraction, réorganisation/suppression/rotation/rognage, compression FlateDecode + purge d'objets, filigrane/numéros/tampons image, métadonnées, export texte/Markdown/HTML, extraction d'images, PDF → Images (`hayro`), Images → PDF.
- **Images (`image`)** : compression, conversion PNG/JPEG/WebP/BMP/TIFF, redimensionnement Lanczos3, recadrage, rotation/miroir, filtres, luminosité/contraste/saturation/netteté, collages en grille, détourage chromatique local, OCR Tesseract paresseux.
- **Projets & Sauvegardes** : CRUD SQLite WAL, sauvegarde automatique, historique des versions + restauration, pièces jointes dédupliquées sur disque par empreinte SHA-256.
- **Audio & Vidéo (`FFmpeg` / `FFprobe`)** : inspection codecs, conversion, découpe, fusion, normalisation `loudnorm`, compression CRF, extraction frames, GIF 2 passes avec palette.
- **Office** : `CSV ↔ PDF` et `Markdown/Texte → PDF` natifs Rust, `PDF → DOCX` multi-modes (OOXML texte natif, fidélité visuelle `hayro`, OCR Tesseract, LibreOffice Headless), `PDF → PDF/A-2b` via Ghostscript.
- **LaTeX Studio** : éditeur CodeMirror 6 (`stex`), 12 modèles complets, aperçu structuré live + aperçu PDF compilé, compilation isolée (`-no-shell-escape`, `openin_any=p`) via Tectonic/MiKTeX/TeX Live.
- **Sécurité & Packaging** : anti path-traversal, anti ZIP-Slip, permissions Tauri minimales, installateurs Windows `.msi` et NSIS `-setup.exe`.

---

## v0.2.0 — Ergonomie Visuelle & Flux Bureau *(Implémenté)*
- **Grille de vignettes PDF interactives** dans *Réorganiser, Pivoter & Rogner* : rendu paresseux des pages via `hayro` avec rotation visuelle en direct.
- **Ouverture directe dans l’Explorateur** (`reveal_in_explorer`) : bouton natif sécurisé (sans shell) depuis les résultats PDF et l’historique des tâches.
- **Traduction dynamique FR / EN** : prise en charge réelle du paramètre `language` sur la navigation, la barre d’état et le tableau de bord.
- **Routage unifié** : accès direct à *Mes Projets* depuis la palette `Ctrl+K` et le catalogue.

---

## v0.3.0 — Sécurité PDF, Aperçu avant validation & Médias illimités *(Accompli)*
- **Protection & Déverrouillage PDF (`pdf.security`)** : chiffrement AES-128 natif (`lopdf` `V4` / `Aes128CryptFilter`) par mot de passe utilisateur/propriétaire, et déverrouillage de PDF protégés.
- **Audio / Vidéo sans limite de taille** : levée du plafond de validation sur les commandes `FFmpeg` / `FFprobe` pour traiter des vidéos multi-Go, et prise en charge de `0 = illimité` dans *Paramètres > Performance*.
- **Aperçu estimé avant validation** : estimation en temps réel des dimensions, pages/frames et fourchette de poids de sortie avant exécution dans les ateliers PDF, Images, Médias et Office.
- **Remplacement direct sécurisé** : interrupteur booléen (`Remplacer le fichier d’origine directement`) écrivant d’abord dans un fichier temporaire validé avant de supprimer l’ancien fichier.

---

## v0.4.0 — Vidéo Ultra-Rapide, Traitement par Lots & Ergonomie Guidée *(Accompli)*
- **Compression Vidéo GPU / Multi-cœurs + Staging Zéro-Copie** : détection paresseuse des encodeurs matériels (`h264_nvenc`, `h264_amf`, `h264_qsv`) avec repli `libx264 -preset veryfast` / `ultrafast`, copie audio directe (`-c:a copy`), prise en charge `WebM VP9`, et `StagingFile` atomique dans le même dossier pour éviter toute double copie lente de gros fichiers.
- **Traitement par lots (`batch.queue`)** : file multi-fichiers unifiée pour compresser plusieurs PDF, images, vidéos ou pistes audio d'un coup avec rapport consolidé et remplacement direct optionnel.
- **Suivi en direct & Guides intégrés** : barre de progression temps réel (`ActiveJobProgress`) avec vitesse/Mo/annulation dans chaque atelier, permissions granulaires PDF AES-128 (`Impression` / `Copie`), guide d'accueil en 3 étapes, catalogue groupé par domaines et mode d'emploi détaillé par outil (`ToolGuideBanner`).

---

## v0.5.0 — Censure PDF réelle, Signature Manuscrite & Détourage Flood-Fill *(Accompli)*
- **Censure & Assainissement PDF (`pdf.redact`)** : réécriture directe des opérateurs de flux (`Tj` / `TJ` avec gestion du crénage) pour supprimer physiquement les chaînes sensibles + purge optionnelle des métadonnées, annotations (`/Annots`), formulaires et scripts (`/JS`, `/JavaScript`, `/OpenAction`, `/AA`).
- **Signature visuelle manuscrite (`pdf.sign`)** : pavé de tracé HTML5 temps réel, incrustation PNG + cartouche datée + empreinte d’intégrité SHA-256 du document source.
- **Détourage connecté par bords (`image.ocr`)** : algorithme BFS flood-fill depuis le périmètre pour préserver les zones claires internes du sujet.

---

## v0.6.0 — Studio Vidéo Multi-Vidéos Parallèle & Remplissage Groupé *(Accompli)*
- **Multi-vidéos simultané dans Studio Vidéo (`video_process_batch`)** : prise en charge de 1 à N vidéos en parallèle (`JoinSet` + `Semaphore` de 1 à 4 vidéos en même temps) pour **toutes** les opérations (Compression, Conversion, Découpe, GIF 2 passes, Extraction frames, Audio MP3, Résolution).
- **Remplissage synchronisé & personnalisation par vidéo** : option *« Tout remplir en même temps »* activée par défaut avec possibilité de personnaliser chaque vidéo (opération, plage début/durée, remplacement direct) et aperçu estimé agrégé.

---

## v0.7.0 — Cartes Séparées, Interfaces Ciblées & Accélération GPU NVENC/AMF/QSV *(Accompli)*
- **Catalogue entièrement séparé par action** : chaque outil Vidéo (7 cartes), Audio (4 cartes incluant *Effets Audio* volume/vitesse `atempo`/inversion `areverse`), Image (6 cartes), Office (4 cartes) et PDF (13 cartes) dispose de sa propre carte et ouvre un atelier épuré ne contenant que ses paramètres exacts + zone de dépôt moderne par glisser-déposer.
- **Accélération carte graphique complète (`media_gpu_info` + `-hwaccel auto`)** : détection et affichage en direct de la carte graphique (`NVIDIA RTX / NVENC H.264 & HEVC`, `AMD Radeon AMF`, `Intel QuickSync`), décodage matériel CUDA/QSV sur compression et redimensionnement, coupe vidéo instantanée sans perte (`-c copy`), et repli CPU automatique garanti.

---

## v0.7.1 — Anti-Alourdissement Vidéo, Test Réel 3s & Finition UI *(Accompli)*
- **Suppression du gonflement vidéo & zéro agrandissement involontaire** : lors d'une compression (`720p max`), une source plus petite (ex. `360p`) reste à sa résolution d'origine sans agrandissement, le CQ NVENC/AMF est calibré et un plafond `-maxrate` / `-bufsize` proportionnel au débit d'origine empêche la génération de fichiers plus lourds que l'original.
- **Protection remplacement & alerte d'alourdissement** : sécurité anti-alourdissement activée par défaut lorsque « Remplacer l'original » est coché (l'original est conservé intact si la sortie dépasse sa taille), et bannière de résultat avertissant explicitement si un fichier a grossi (`+X%`) ou rétréci (`-X%`).
- **Détail de rendu réel & Test 3 secondes (`video_preview_compress`)** : remplacement de l'estimation floue par l'affichage du débit source, du plafond bitrate FFmpeg et d'un bouton **« Tester un extrait réel (3s) »** mesurant le poids, la résolution et l'encodeur exacts sur 3 secondes avant validation.
- **Corrections visuelles & chemins Windows** : alignement propre des grilles `.opt-grid` (`align-items: end`), libellés `<select>` raccourcis sans troncature et suppression du préfixe `\\?\` (`clean_display_path`) dans les chemins affichés.

---

## v0.7.2 — Détection Terminal, Installateur Intégré, Traitements Étendus & Canal Nightly *(Accompli)*
- **Paramètres → Détection automatique Terminal (`where` / `which`)** : bouton dédiée qui interroge le terminal système et les répertoires standards pour localiser automatiquement FFmpeg, LibreOffice, Tectonic, MiKTeX, Tesseract et Ghostscript (ou indique explicitement leur absence), et pré-remplit leurs chemins personnalisés.
- **Diagnostic → Installation & Mises à jour directes des moteurs** : boutons **« Installer »** et **« Mettre à jour »** directement depuis l’application (`winget` / `scoop` / `cargo`), détection de versions/mises à jour disponibles (`winget list --upgrade-available`), et priorité absolue aux moteurs **100 % natifs Rust** (`csv_to_pdf`, `md_to_pdf`, `docx_to_pdf_native`, `pdf_to_docx`, `pdf.compare`, Suite PDF & Images) afin d’utiliser le strict minimum de dépendances externes.
- **Nouveaux traitements maximum** :
  - **Vidéo & Audio** : `video.merge` (fusion multi-vidéos flux direct / GPU unifié), `video.mute` (retrait audio instantané `-c:v copy -an`), `video.enhance` (désentrelacement `yadif`, débruitage + normalisation EBU R128), `video.subtitles` (extraction SRT/VTT), fondus `afade` et normalisation EBU R128 dans Effets Audio.
  - **PDF Natif Rust** : `pdf.compare` (comparaison texte + visuelle pixel par pixel page par page sans outil externe).
  - **Traitement par lots étendu (14 modes)** : Vidéo (Compression GPU, Mute, Améliorer, Extract Audio), Audio (Conversion + EBU R128), PDF (Compression, Filigrane/Numéros, Chiffrement AES-128, Export Texte), Images (Conversion, Redim/Rotation, Filtres photo, Détourage PNG), Office → PDF.
- **Mises à jour automatiques Stable & Nightly (`updater` + GitHub Actions)** : vérification des releases GitHub selon le canal choisi (*Stable* ou *Nightly*), notification dans la barre d’état, téléchargement et lancement direct de l’installateur depuis l’application, et workflows CI + Release + Nightly prêts sur GitHub (`MohamedDaboub/rustpdf-studio`).

---

## v0.8.0 — Compression Calibrée, Comparateur Visuel Avant/Après, Éditeur Vidéo & Dézippage Économe SSD *(Accompli)*
- **Compression Vidéo Avancée (`video.compress`)** : profils de compression rapides (*Léger* CRF 21, *Équilibré* CRF 26, *Fort* CRF 31 + audio AAC 96k, ou *Personnalisé*) et **Poids cible max en Mo** (`targetSizeMb`) calculant automatiquement `-b:v`, `-maxrate` et `-bufsize` FFmpeg pour respecter la taille voulue sans jamais sur-alourdir.
- **Éditeur Vidéo complet (`video.edit`)** : recadrage de ratio (`16:9`, `9:16` Vertical Shorts/Reels, `1:1` Carré, `4:3`), rotation (`0°`/`90°`/`180°`/`270°`), miroir horizontal/vertical et vitesse de lecture (`0.5×` à `2.0×` via `setpts` + `atempo`) accélérés GPU/CPU.
- **Affichage Delta & Comparateur Visuel Avant / Après (`SizeDeltaBanner` & `BeforeAfterSlider`)** :
  - Bannière directe de gain ou d'alerte (`50.0 Mo  ───►  20.0 Mo` · `-30.0 Mo (-60%)`) sur les ateliers Vidéo, Image, PDF Compress et Traitement par lots.
  - Curseur interactif glissant et vue côte à côte **Avant / Après** sur images réelles (via `image_preview_compare`) et sur extraits vidéo 3s (frames avant/après de `video_preview_compress`).
- **Dézippeur Économe SSD + Suppression Auto (`storage.zip_extract` — 100 % Natif Rust)** :
  - Conçu pour les volumes SSD à faible espace disponible : lecture du répertoire central, extraction en ordre décroissant de `header_start`, **troncature progressive du `.zip` sur disque (`File::set_len`)** au fil de la libération d'espace et suppression finale automatique de l'archive source, avec protection anti ZIP-Slip et anti-liens symboliques.

---

## v0.8.1 — Modes Prédéfinis Globaux, Page Matériel PC, Tous Encodeurs GPU/CPU, Instance Unique & Gestion MSI *(Accompli)*
- **Instance unique (`tauri-plugin-single-instance`)** : empêche le lancement en double de RustPDF Studio et focalise automatiquement la fenêtre existante.
- **Modes de compression prédéfinis en 1 clic (`PresetChips`) sur toutes les fonctions** :
  - **Vidéo (`video.compress`)** : *Équilibré*, *Discord/Web < 25 Mo*, *Ultra-Compact H.265*, *AV1 Nouvelle Génération*, *Mobile 480p*, *Archive HD*.
  - **Audio (`audio.convert`)** : *Équilibré MP3 192k*, *Voix/Podcast 96k*, *Opus 112k*, *MP3 320k*, *FLAC Sans perte*.
  - **Images (`image.*`)** : *WebP Ultra-Léger 72%*, *WebP Équilibré 85%*, *JPEG Universel 82%*, *Archive HD 94%*, *PNG Sans perte*.
  - **PDF (`pdf.compress`)** : 3 niveaux backends (`light`, `balanced`, `strong` avec purge métadonnées/vignettes) + presets dans **Traitement par lots**.
- **Tous les encodeurs GPU & CPU vidéo** : NVIDIA NVENC (`h264_nvenc`, `hevc_nvenc`, `av1_nvenc`), AMD AMF (`h264_amf`, `hevc_amf`, `av1_amf`), Intel QSV (`h264_qsv`, `hevc_qsv`, `av1_qsv`), Apple VideoToolbox, CPU (`libx264`, `libx265`, `libsvtav1`, `libvpx-vp9`) + presets de vitesse complets (`ultrafast` → `slow`).
- **Page dédiée « Système & Matériel PC » (`SystemView`)** : inventaire complet Processeur (cœurs/threads/fréquence/%), Carte(s) graphique(s) (VRAM, pilote, température, encodeurs actifs), Carte mère & BIOS, RAM & barrettes DIMM, Disques SSD/HDD avec alerte espace faible, et copie presse-papier.
- **Installation/Mise à niveau système des moteurs + Gestion MSI/EXE complète** : mise à jour système complète (`--force` + rafraîchissement du `PATH` Registre Windows + invalidation cache GPU), support `msiexec /i` lors des mises à jour MSI in-place, sélection `.msi` / `.exe`, et **désinstallation intégrée** (`msiexec /x {ProductCode}` ou NSIS).

---

## v0.8.1.1 — Télémétrie PC Live, Mise à jour Auto-Relance, Compression PDF Images Avancée, Purge Historique & Finition Rédactionnelle *(Accompli)*
- **Page « Système & Matériel PC » en temps réel (1,5s)** : actualisation automatique continue sans scintillement (télémétrie CPU %, RAM utilisée/libre, température GPU et disques via `System` persistant + cache CIM/WMI matériel statique) avec contrôle Marche/Pause en direct.
- **Mise à jour fluide en 1 clic avec installation automatique & relance (`updater`)** : détection 4 segments (`0.8.1.1`), téléchargement puis exécution automatique en mode passif (`msiexec /i ... /passive /norestart` sur MSI, `/S` sur NSIS) après fermeture propre de l’instance et redémarrage automatique de l’application mise à jour sans désinstallation manuelle préalable.
- **Compression PDF haute efficacité sur images embarquées (`compress_pdf_with_level`)** : décodage natif Rust des flux `/DCTDecode` et `/FlateDecode` (incluant prédicteurs PNG `10..=15` et préservation d'alignement `/SMask`), rééchantillonnage adaptatif et réencodage JPEG calibré par profil (`light`, `balanced`, `strong`) pour réduire massivement le poids des PDF riches en images (gains typiques de 50 % à 80 % sur documents scannés/illustrés).
- **Historique & Tâches modulaires (`HistoryView`)** : suppression unitaire, sélection multiple par cases à cocher, purge des tâches terminées/échouées, vidage complet de l’historique et gestion des fichiers récents SQLite.
- **Rédaction technique normalisée** : harmonisation professionnelle des descriptions et guides dans l’ensemble de l’application.

---

## v0.8.2 — Correctif Détection Hotfix, Suppression Builds Nightly & Fiabilisation Mise à jour *(Accompli)*
- **Détection des mises à jour mineures & correctifs** : comparaison sémantique 4 segments (`0.8.1 < 0.8.1.1 < 0.8.2`) et possibilité de réinstaller directement la dernière release publiée depuis Paramètres ou Matériel PC.
- **Suppression des builds Nightly automatiques** : retrait du déclencheur quotidien `schedule` et des pré-versions Nightly sur GitHub ; les releases sont uniquement publiées à la demande lors d'une nouvelle version.

---

## v0.8.3 — Mise à jour Automatique Native (`--finish-update`) & Vérification SHA-256 *(Accompli)*
- **Architecture inspirée de `craft-launcher`** : suppression du programme d’installation NSIS interactif (« *Already Installed / Uninstall before installing* ») au profit de deux paquets propres : **Windows Installer (`.msi`)** et **Archive Portable autonome (`-windows-x64-portable.zip`)** accompagnés d’un fichier **`SHA256SUMS.txt`**.
- **Assistant natif Rust de mise à jour (`try_run_update_helper`)** :
  - Lors d’une mise à jour, l’application télécharge l’artéfact officiel depuis GitHub Releases, vérifie son empreinte **SHA-256**, copie l’exécutable courant en assistant isolé, ferme l’instance active, applique la mise à jour (remplacement binaire atomique sur archive portable ou `msiexec` silencieux/passif avec préservation du contexte `ALLUSERS` sur MSI), puis relance automatiquement l’application mise à jour.

---

## v0.9.0 — Convertisseur Universel PDF Bidirectionnel (Tout ↔ PDF, 100 % Natif Rust) *(Accompli)*
- **Nouvel atelier unifié « Convertisseur Universel PDF (`pdf.convert`) »** : point d’entrée complet regroupant **17 cibles `PDF → Formats`** et **13 sources `Formats → PDF`** avec sélection visuelle par catégories, aperçu PDF en direct, choix DPI / format de page / moteur et remplacement direct optionnel.
- **Images & Vecteur (`hayro` + `image` + `lopdf`)** :
  - `PDF → JPEG, PNG, WebP, TIFF, BMP, SVG` à DPI configurables (96 à 300 DPI).
  - `JPEG, PNG, WebP, TIFF, BMP → PDF` avec transcodage sécurisé automatique vers XObject PDF.
- **Bureautique, Web, Ebook & Données 100 % natifs Rust (zéro LibreOffice requis)** :
  - `PDF → Excel (.xlsx)` avec détection intelligente des colonnes, `PDF → PowerPoint (.pptx)` 16:9 haute fidélité page par page, `PDF → Word (.docx)` (texte / visuel / OCR), `PDF → EPUB (.epub)`, `PDF → HTML / Markdown / TXT / JSON / RTF / CSV` et `PDF → PDF/A-2b`.
  - `Word (.docx/.doc/.odt)`, `Excel (.xlsx/.ods/.xls)`, `PowerPoint (.pptx/.odp/.ppt)`, `HTML (.html/.htm)`, `EPUB (.epub)`, `RTF (.rtf)`, `JSON/XML/Log`, `Markdown/TXT` et `CSV → PDF` avec encodage WinAnsi fidèle des accents français.
- **Compression & Audit PDF avancés (inspirés de `storytold/pdfcraft`)** :
  - **Optimiseur `pdf.compress` multi-niveaux (`Léger`, `Équilibré`, `Fort`, `Ultra Mobile`)** : mesure de la résolution réelle d’affichage (`cm ... Do`) par image, rééchantillonnage bicubique `Catmull-Rom`, détection auto niveaux de gris & compaction monochrome 1-bit FlateDecode, déduplication SHA-256 des images/polices identiques, purge des `/XObject` inutilisés et garde-fou strict anti-gonflement.
  - **Audit d’espace PDF (`pdf_audit_space`)** : graphique de répartition par catégorie (`Images`, `Polices`, `Contenu`, `Métadonnées`, `Annotations`) dans *Compresser PDF*.
  - **Audit de censures factices (`pdf_audit_redactions`)** : détection des rectangles opaques noirs/blancs ou marques `/Redact` posés au-dessus d’un texte resté extractible dans *Censure & Assainissement*.
- **Correctif fiabilité mise à jour automatique (`--finish-update`)** : suppression de `DETACHED_PROCESS`, CWD isolé dans `update-helper`, élévation UAC `ShellExecute` pour les MSI Per-Machine (`ALLUSERS=1`), journal `update-helper.log` et `msi-install.log`, et relance GUI garantie après installation.

---

## v0.9.3.1 — Compression PDF iLovePDF Réelle (fix `\\?\`), Drag&Drop Pointeur, Langue Live FR/EN/AR, LaTeX Install/Aperçus & Audio Pro *(Accompli)*
- **Correctif majeur Compression PDF (`64 Mo → ultra-léger`)** : suppression du préfixe Windows `\\?\` qui faisait échouer silencieusement Ghostscript (`/undefinedfilename`), ajout de `-dPassThroughJPEGImages=false`, seuils `-dColorImageDownsampleThreshold=1.0`, `-dColorImageFilter=/DCTEncode`, et profils calibrés (`extreme` 72 DPI Q38, `recommended` 120 DPI Q55, `low` 200 DPI Q80).
- **Changement de langue en direct FR / EN / AR (RTL)** : application instantanée dès la sélection dans *Paramètres* (`appStore.applyLanguage`) et traduction étendue dans *Catalogue*, *Accueil*, *Navigation* et *Paramètres*.
- **Dépôt GitHub aligné sur `MohamedDaboub/rustpdf-studio`**.
- **Réorganisation par glisser-déposer pointeur (`VisualOrderOrganizer`)** : clic maintenu → déplacement fluide de n’importe quelle carte vers n’importe quel index (compatible Tauri WebView2) avec indicateur flottant et surbrillance de la cible.
- **Bibliothèque LaTeX améliorée** : aperçus visuels SVG hors ligne du rendu de chaque famille de paquets + **installation et suppression** directe des paquets (`mpm` MiKTeX / `tlmgr` TeX Live) avec **boîte de confirmation Oui/Non et avertissement**.
- **Audio enrichi** : réduction de bruit (`afftdn`), clarté voix/podcast (`acompressor` + filtres), boost basses, suppression des silences (`silenceremove`) et mode Mono/Stéréo.
- **Moteurs externes détectés** : bouton *Mettre à jour* plus clair et bouton *Tout mettre à jour* dans *Paramètres*.

---

## v0.9.3 — Miniatures & Drag&Drop fiabilisés, FR/EN/AR (RTL), LaTeX Projets/Images & Bibliothèque (Mo) *(Accompli)*
- **Miniatures `VisualOrderOrganizer` corrigées & optimisées** : normalisation des chemins Windows (`\\?\` vs standard), chargement progressif par lots de 6, encodage JPEG q=80 (~5–10× plus léger et rapide sur 20+ photos) et tolérance aux images illisibles.
- **Glisser-déposer fiable** : réorganisation HTML5 (`dataTransfer`) compatible WebView2 + dépôt direct de fichiers depuis l’Explorateur Windows.
- **Traduction complète FR / EN / AR (RTL)** : support natif de l’Arabe (`dir="rtl"`, `border-inline-end`), Français et Anglais dans la navigation, la barre d’état, le tableau de bord et les paramètres.
- **Correction encodage FR & design Paramètres** : élimination complète des caractères mojibake (`Ã `, `Ã©`, etc.) dans `updater/mod.rs` et `commands/pdf.rs`, lecture/écriture UTF-8 sans BOM dans `scripts/hotfix.ps1`, et alignement parfait (`align-items: end`) dans *Performance, Sécurité & Sauvegardes*.
- **Dépôt GitHub migré vers `M-D-Dragon/rustpdf-studio`** partout dans le code, les paramètres par défaut, le remote `git` et les tests.
- **LaTeX Studio complet (façon Overleaf) & Bibliothèque de paquets (Mo)** :
  - Explorateur de projets LaTeX (`Mes Projets`), dossier **`images/`** par projet avec glisser-déposer, miniatures en direct, insertion 1-clic `\includegraphics[width=0.8\linewidth]{images/...}`, prévisualisation des images dans *Aperçu*, copie automatique dans `images/` à la compilation, et export du dossier complet (`main.tex` + `images/`).
  - Page **Bibliothèque LaTeX** (accessible dans *LaTeX Studio* et dans la section *LaTeX*) : 27 paquets essentiels classés par catégorie avec **poids en Mo/Ko**, statut `Installé` / `Catalogue` vérifié via `kpsewhich` / Tectonic, taille du cache local Tectonic et insertion `\usepackage{...}` en 1 clic.

---

## v0.9.2 — Correctif Compression PDF, Hero Accueil, Télémétrie PC Étendue & Mode Hotfix Rapide *(Accompli)*
- **Correctif `PdfWorkbench` ($effect `untrack`) & compression multi-PDF** : correction du ré-effacement réactif lors de la sélection d’un PDF dans *Compresser PDF* (le bouton *Valider et exécuter* s’active immédiatement et gère désormais 1 ou plusieurs PDF).
- **Hero Page d’Accueil rééquilibré** : barre de recherche pleine largeur non écrasée + rangée dédiée d’accès rapides.
- **Système & Matériel PC enrichi + Audit Compatibilité PC 2016+** : charge temps réel par thread CPU, caches L2/L3, fréquence max, Swap/mémoire virtuelle, format DIMM/SO-DIMM, Secure Boot / TPM / UEFI, batterie/secteur, charge & VRAM GPU en direct, taux d’affichage `Hz`, cartes réseau & trafic RX/TX, et bilan automatique de compatibilité (Windows 10/11 x64, CPU x86-64 SSE2 sans AVX2 requis, WebView2, repli CPU vidéo).
- **Mode Hotfix Rapide** : script `pnpm hotfix -- <version> [-FullMsi] [-Publish]`, workflow `.github/workflows/hotfix.yml` et support du **Patch Hotfix Rapide (`.zip`)** dans l’updater natif (avec élévation auto si installé dans `Program Files`).

---

## v0.9.1 — Compression PDF façon iLovePDF, Fusion & Assemblage Universel (1→10) *(Accompli)*
- **Compression PDF hybride façon iLovePDF (`compress_pdf_smart` + `save_pdf_modern`)** :
  - **3 profils clairs** : *Hyper-compression* (72 DPI + N&B 1-bit + purge totale), *Compression recommandée* par défaut (150 DPI + déduplication SHA-256 + flux `/ObjStm` PDF 1.5) et *Basse compression* (240 DPI haute fidélité).
  - **Moteur hybride sans gonflement** : combine l’optimiseur natif Rust (incluant décodage `DeviceCMYK` / `CalRGB` / `CalGray` et `/ObjStm`) avec Ghostscript (`-dPDFSETTINGS=/screen | /ebook | /printer`, sous-ensembles de polices et rééchantillonnage bicubique), puis sélectionne automatiquement le fichier valide le plus léger.
  - **Bilan circulaire `% ÉCONOMISÉS` & enchaînement rapide** : jauge SVG animée (*« Votre PDF est désormais XX% plus petit ! »*, poids Avant → Après, moteur retenu) et boutons **« Continuer avec ce PDF vers… »** (*Fusionner*, *Diviser*, *Filigrane*, *Protéger AES*, *Censurer*, *Convertir*).
- **Nouvel atelier « Fusion & Assemblage (`merge.studio`) »** : point unifié pour **Images → PDF**, **Fusion d’Images** (Verticale, Horizontale, Grille), **Fusion PDF**, **Fusion Vidéo** et **Fusion Audio** avec nom de fichier de sortie personnalisable.
- **Organiseur visuel interactif (`VisualOrderOrganizer`)** :
  - Miniatures haute netteté (`image_thumbnails` pour PNG/JPEG/WebP/TIFF/BMP et `pdf_preview_page` pour PDF), glisser-déposer direct, promotion en `Page 1` en 1 clic, rotation `+90°` par image et nom/titre personnalisé par page (`images_to_pdf_configured`).
  - **Tri naturel `1 → 10` (`Intl.Collator`)** automatique ou à la demande pour éviter le mélange `1, 10, 2`.
  - **Aperçu interactif de la 1ère Page** (et navigation Page 1..N) reproduisant en direct la feuille A4 / US Letter / Ajusté, les marges, les rotations, les titres et la disposition d’assemblage d’images avant exportation.

---

## v1.0.0 — Consolidation Multi-OS & Distribution *(Prochaine étape)*
- **Tests E2E WebDriver Tauri** automatisés sur l’interface complète.
- **Packaging multi-plateforme** : `.dmg` (macOS Universal) et `.AppImage` / `.deb` (Linux) via CI reproductible.
- **Éditeur PDF interactif avancé** : annotations vectorielles, surlignage et édition de champs de formulaires AcroForm.
