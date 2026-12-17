# RustPDF Studio

**RustPDF Studio** est une suite professionnelle de traitement local de documents et médias, construite avec **Rust**, **Tauri 2**, **Svelte 5 (TypeScript)** et **SQLite**.

---

## Principes directeurs

1. **100 % local & hors ligne** : aucun fichier utilisateur n’est envoyé sur un serveur distant ; toutes les polices (`@fontsource`), icônes (`lucide-svelte`) et scripts (CodeMirror 6) sont embarqués localement.
2. **Démarrage rapide & chargement paresseux** : ni FFmpeg, ni Tesseract, ni LibreOffice, ni les moteurs LaTeX ne sont initialisés au démarrage. Les vues Svelte et les moteurs backend sont chargés à la demande.
3. **File de tâches asynchrone bornée** : exécution parallèle limitée (`max_concurrent_jobs`), progression réelle via événements Tauri et annulation coopérative.
4. **Sécurité intégrée** : validation des chemins (anti path-traversal), extraction ZIP durcie (anti ZIP-Slip et quotas), exécution de binaires externes sans shell, dossiers temporaires RAII nettoyés automatiquement.

---

## Architecture du projet

```text
rustpdf-studio/
├── src-tauri/
│   ├── capabilities/default.json    # Permissions Tauri 2 minimales
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs / lib.rs         # Bootstrap léger
│       ├── commands/                # Commandes Tauri par domaine (pdf, image, media, office, latex, projects)
│       ├── config/                  # Paramètres persistés & diagnostic système
│       ├── database/                # SQLite WAL (rusqlite bundled)
│       ├── errors/                  # AppError structuré -> { code, message, hint, recoverable }
│       ├── jobs/                    # JobManager borné + CancelToken + événements Tauri
│       ├── modules/                 # Registre central paresseux & moteurs métier
│       ├── security/                # PathValidator & safe_extract_zip
│       ├── services/                # AppState partagé
│       └── storage/                 # TempWorkspace RAII & AssetStore SHA-256
├── src/
│   ├── app/registry.ts              # Registre de vues paresseuses (code-splitting Vite)
│   ├── components/                  # ToolCard, CommandPalette (Ctrl+K), FilePickerList, JobDrawer, ToastHost
│   ├── layouts/                     # AppShell, TopBar, Sidebar, StatusBar
│   ├── modules/                     # Home, ToolsCatalog, PDF, Image, Media, Office, LaTeX Studio, Projects, Settings, History
│   ├── services/tauri.ts            # Client IPC typé
│   ├── stores/app.svelte.ts         # État réactif Svelte 5
│   └── styles/                      # Design system Darkroom Precision Studio (thèmes sombre & clair)
├── docs/ARCHITECTURE.md
├── docs/ROADMAP.md
└── README.md
```

---

## Moteurs & Dépendances

### Intégrés nativement en Rust (0 moteur externe requis)
- **PDF** : `lopdf` + `hayro` + `image` + `flate2` + `sha2` (**Convertisseur Universel Tout ↔ PDF** : `PDF ↔ JPEG/PNG/WebP/TIFF/BMP/SVG`, `PDF ↔ DOCX/XLSX/PPTX/EPUB/HTML/RTF/JSON/Markdown/CSV/TXT`, fusion, division, extraction, réorganisation/rotation/rognage sur vignettes, **compression hybride façon iLovePDF** avec 3 profils, flux `/ObjStm` PDF 1.5, jauge `% ÉCONOMISÉS` et enchaînement rapide, filigrane/numéros/tampons, chiffrement AES-128, censure physique, signature manuscrite SHA-256, métadonnées, **comparaison texte + visuelle de 2 PDF**).
- **Images** : `image` (compression, conversion PNG/JPEG/WebP/BMP/TIFF, fusion verticale/horizontale/grille avec miniatures et rotation, redimensionnement Lanczos3, recadrage, rotation/miroir, filtres, luminosité/contraste/saturation/netteté, détourage chromatique BFS local).
- **Fusion & Assemblage (`merge.studio`)** : organiseur visuel par glisser-déposer avec tri naturel `1→10`, noms/titres par page, rotation individuelle et **aperçu en direct de la 1ère page** avant export PDF, Collage/Fusion d'Images, PDF, Vidéo ou Audio.
- **Office natif** : `CSV ↔ PDF`, `Markdown/TXT/HTML/EPUB/RTF/JSON ↔ PDF`, `DOCX ↔ PDF`, `XLSX/ODS ↔ PDF` et `PPTX/ODP ↔ PDF` 100 % natifs Rust (sans LibreOffice).
- **Traitement par lots (14 modes)** : compression/optimisation vidéo GPU, suppression audio, amélioration vidéo, audio normalisé EBU R128, PDF (compression, filigrane, chiffrement AES-128, export texte), Images (conversion, redim/rotation, filtres, détourage) et Office → PDF.
- **Stockage & Dézippeur Économe SSD (`storage.zip_extract`)** : extraction de fichiers `.zip` volumineux par troncature progressive sur disque (libère l’espace au fur et à mesure, pic proche de la taille extraite seule) + suppression automatique finale de l’archive.
- **Comparateur Avant / Après & Bilan de Poids** : curseur interactif avant/après sur Images et extraits Vidéo, et affichage direct du delta de poids (`50.0 Mo → 20.0 Mo | -30.0 Mo`).
- **Mises à jour intégrées** : détection et installation de nouvelles versions **Stable** et **Nightly** via GitHub Releases.
- **Base de données** : SQLite 3 (`rusqlite` `bundled`, mode WAL) avec stockage dédupliqué SHA-256 des pièces jointes sur disque.

### Moteurs externes optionnels (détection Terminal & installation en 1 clic dans Paramètres)
| Moteur | Usage | Installation Windows |
| :--- | :--- | :--- |
| `ffmpeg` / `ffprobe` | Audio & Vidéo (compression GPU NVENC/AMF/QSV, découpe, fusion, suppression audio, sous-titres, normalisation, GIF 2 passes, frames) | `winget install Gyan.FFmpeg` |
| `soffice` (LibreOffice) | Optionnel — mise en page fidèle Word / Excel / PowerPoint ↔ PDF | `winget install TheDocumentFoundation.LibreOffice` |
| `tectonic` / `pdflatex` | Compilation PDF du Studio LaTeX (aperçu structuré actif sans moteur externe) | `cargo install tectonic` ou `winget install MiKTeX.MiKTeX` |
| `tesseract` | OCR sur images et scans | `winget install UB-Mannheim.TesseractOCR` |
| `ghostscript` | Normalisation archivistique PDF/A-2b | `winget install ArtifexSoftware.Ghostscript` |

---

## Commandes de développement, tests et packaging

```powershell
# Installer les dépendances frontend
pnpm install --allow-build esbuild

# Vérifications frontend (TypeScript + Svelte)
pnpm check
pnpm build

# Tests et lint Rust
cd src-tauri
cargo test
cargo clippy --all-targets -- -D warnings

# Lancer l'application en développement
pnpm tauri dev

# Compiler l'application Windows (release)
pnpm tauri build
```
