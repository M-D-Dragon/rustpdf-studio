# Architecture Technique — RustPDF Studio

## 1. Stratégie de stockage (SQLite + Disque SHA-256)

Afin d'éviter la saturation mémoire et la croissance incontrôlée de `rustpdf_studio.db`, les fichiers binaires volumineux (images, PDF joints aux projets LaTeX) ne sont **jamais** stockés en `BLOB` dans SQLite :

1. Lors de l'ajout d'une pièce jointe (`project_add_asset`), le fichier est lu par flux (tampons de 64 Ko) pour calculer son empreinte `SHA-256`.
2. Le binaire est stocké une seule fois dans `<app_data_dir>/assets/<2_premiers_hex>/<sha256>`.
3. SQLite (`project_assets`) ne conserve que `(project_id, filename, mime_type, sha256, size_bytes)`.
4. Lors de la suppression d'un projet ou d'une pièce jointe, le compteur de références sur `sha256` est vérifié et le fichier disque est purgé lorsqu'il atteint zéro.

## 2. Ajouter un nouvel outil modulaire

1. **Backend Rust** :
   - Implémenter la logique métier dans `src-tauri/src/modules/<domaine>/`.
   - Exposer une commande asynchrone dans `src-tauri/src/commands/<domaine>.rs` validant systématiquement les entrées via `PathValidator`.
   - Enregistrer la commande dans `tauri::generate_handler!` (`src-tauri/src/lib.rs`) et déclarer la fiche descriptive dans `catalog_descriptors()` (`src-tauri/src/modules/mod.rs`).
2. **Frontend Svelte** :
   - Ajouter la méthode typée dans `src/services/tauri.ts`.
   - Créer la vue dans `src/modules/<domaine>/` et l'associer via un import dynamique `() => import(...)` dans `src/app/registry.ts`.

## 3. Sécurité & Isolation

- **Chemins** : rejet des séquences `..`, octets nuls, chemins non réguliers et fichiers dépassant `max_file_size_mb`.
- **Archives ZIP** : `safe_extract_zip` rejette tout chemin absolu, préfixe lecteur Windows (`C:\`), composante `..`, et applique un plafond sur le nombre d'entrées et la taille totale décompressée.
- **Processus externes** : appel direct via `Command::new(binary).arg(...)` sans interpréteur shell ; `LaTeX` s'exécute dans un `TempWorkspace` RAII isolé avec `-no-shell-escape` et `openin_any=p`.
