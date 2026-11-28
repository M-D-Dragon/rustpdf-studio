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

### Intégrés nativement en Rust (aucune installation requise)
- **PDF** : `lopdf` + `hayro` (rasterizer pur Rust PDF → PNG/JPEG/WebP) + `image` + `flate2` (fusion, division, extraction, réorganisation/rotation/rognage, compression, filigrane/numéros/tampons, métadonnées, extraction texte/Markdown/HTML/images, Images → PDF).
- **Images** : `image` (compression, conversion PNG/JPEG/WebP/BMP/TIFF, redimensionnement Lanczos3, recadrage, rotation/miroir, filtres, luminosité/contraste/saturation/netteté, collages, détourage chromatique local).
- **Office natif** : `CSV → PDF` paginé et `PDF → CSV`.
- **Base de données** : SQLite 3 (`rusqlite` `bundled`, mode WAL) avec stockage dédupliqué SHA-256 des pièces jointes sur disque.

### Moteurs externes optionnels (détectés à la demande)
| Moteur | Usage | Installation Windows |
| :--- | :--- | :--- |
| `ffmpeg` / `ffprobe` | Audio & Vidéo (conversion, découpe, fusion, normalisation, compression, GIF 2 passes, frames) | `winget install Gyan.FFmpeg` |
| `soffice` (LibreOffice) | Conversions fidèles Word / Excel / PowerPoint ↔ PDF | `winget install TheDocumentFoundation.LibreOffice` |
| `tectonic` / `pdflatex` | Compilation PDF du Studio LaTeX (mode isolé `-no-shell-escape`) | `cargo install tectonic` ou `winget install MiKTeX.MiKTeX` |
| `tesseract` | OCR sur images et scans | `winget install UB-Mannheim.TesseractOCR` |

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
