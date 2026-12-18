use crate::config::{resolve_binary, AppSettings};
use crate::errors::{AppError, AppResult};
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexPackageInfo {
    pub name: String,
    pub category: String,
    pub description: String,
    pub snippet: String,
    pub example: String,
    pub size_mb: f64,
    pub installed: bool,
    pub engine_note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexLibraryReport {
    pub compiler_name: Option<String>,
    pub package_manager: Option<String>,
    pub kpsewhich_available: bool,
    pub local_cache_mb: f64,
    pub total_catalog_size_mb: f64,
    pub installed_count: usize,
    pub total_count: usize,
    pub packages: Vec<LatexPackageInfo>,
}

struct PkgSeed {
    name: &'static str,
    category: &'static str,
    description: &'static str,
    snippet: &'static str,
    example: &'static str,
    size_mb: f64,
    engine_note: &'static str,
}

const CATALOG: &[PkgSeed] = &[
    PkgSeed {
        name: "amsmath",
        category: "Mathématiques",
        description: "Équations multi-lignes, matrices, environnements align/gather et opérateurs avancés.",
        snippet: "\\usepackage{amsmath}",
        example: "\\begin{align}\n  E &= mc^2\n\\end{align}",
        size_mb: 1.8,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "amssymb",
        category: "Mathématiques",
        description: "Symboles mathématiques AMS complets (ensembles ℝ, ℕ, flèches, relations).",
        snippet: "\\usepackage{amssymb}",
        example: "$x \\in \\mathbb{R},\\; \\forall n \\in \\mathbb{N}$",
        size_mb: 3.4,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "mathtools",
        category: "Mathématiques",
        description: "Extensions modernes d'amsmath : délimiteurs adaptatifs, empilements, numérotation fine.",
        snippet: "\\usepackage{mathtools}",
        example: "\\DeclarePairedDelimiter{\\norm}{\\lVert}{\\rVert}",
        size_mb: 1.2,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "siunitx",
        category: "Sciences",
        description: "Formatage typographique strict des unités physiques (SI) et alignement des nombres.",
        snippet: "\\usepackage{siunitx}",
        example: "\\qty{9.81}{\\meter\\per\\second\\squared}",
        size_mb: 2.1,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "chemfig",
        category: "Sciences",
        description: "Dessin vectoriel de formules chimiques et mécanismes réactionnels.",
        snippet: "\\usepackage{chemfig}",
        example: "\\chemfig{H-C(-[2]H)(-[6]H)-H}",
        size_mb: 2.9,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "graphicx",
        category: "Images & Graphiques",
        description: "Insertion, redimensionnement et rotation d'images (PNG, JPEG, PDF vectoriel).",
        snippet: "\\usepackage{graphicx}",
        example: "\\includegraphics[width=0.8\\linewidth]{images/figure.png}",
        size_mb: 0.9,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "xcolor",
        category: "Images & Graphiques",
        description: "Gestion avancée des couleurs HTML, RGB, CMYK et mélanges (ex. blue!15).",
        snippet: "\\usepackage{xcolor}",
        example: "\\textcolor[HTML]{E85D3F}{Texte mis en avant}",
        size_mb: 0.7,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "tikz",
        category: "Images & Graphiques",
        description: "Moteur vectoriel puissant pour schémas, organigrammes, graphes et géométrie.",
        snippet: "\\usepackage{tikz}",
        example: "\\begin{tikzpicture}\\draw (0,0) circle (1cm);\\end{tikzpicture}",
        size_mb: 26.5,
        engine_note: "Tous moteurs (PGF)",
    },
    PkgSeed {
        name: "pgfplots",
        category: "Images & Graphiques",
        description: "Courbes scientifiques 2D/3D, histogrammes et tracés CSV de haute qualité.",
        snippet: "\\usepackage{pgfplots}\n\\pgfplotsset{compat=1.18}",
        example: "\\begin{axis}\\addplot {x^2};\\end{axis}",
        size_mb: 18.4,
        engine_note: "Dépend de TikZ",
    },
    PkgSeed {
        name: "float",
        category: "Images & Graphiques",
        description: "Placement exact des figures et tableaux grâce à l'option [H].",
        snippet: "\\usepackage{float}",
        example: "\\begin{figure}[H] ... \\end{figure}",
        size_mb: 0.2,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "subcaption",
        category: "Images & Graphiques",
        description: "Sous-figures (a), (b) côte à côte avec légendes individuelles.",
        snippet: "\\usepackage{subcaption}",
        example: "\\begin{subfigure}{0.48\\linewidth}...\\end{subfigure}",
        size_mb: 0.6,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "svg",
        category: "Images & Graphiques",
        description: "Inclusion directe de fichiers SVG (conversion vectorielle automatique).",
        snippet: "\\usepackage{svg}",
        example: "\\includesvg[width=0.6\\linewidth]{images/schema}",
        size_mb: 0.8,
        engine_note: "Nécessite Inkscape",
    },
    PkgSeed {
        name: "geometry",
        category: "Mise en page",
        description: "Configuration précise des marges, format A4/Letter, en-têtes et pieds de page.",
        snippet: "\\usepackage[a4paper,margin=2cm]{geometry}",
        example: "\\newgeometry{margin=1.5cm}",
        size_mb: 0.5,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "fancyhdr",
        category: "Mise en page",
        description: "En-têtes et pieds de page personnalisés (numéros de page, titre courant, logo).",
        snippet: "\\usepackage{fancyhdr}\n\\pagestyle{fancy}",
        example: "\\fancyhead[L]{Mon Rapport}\\fancyfoot[C]{\\thepage}",
        size_mb: 0.4,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "microtype",
        category: "Mise en page",
        description: "Micro-typographie avancée (protrusion, expansion) pour un rendu éditorial parfait.",
        snippet: "\\usepackage{microtype}",
        example: "Actif automatiquement sur tout le document.",
        size_mb: 1.9,
        engine_note: "pdfLaTeX / LuaLaTeX / XeLaTeX",
    },
    PkgSeed {
        name: "hyperref",
        category: "Mise en page",
        description: "Liens cliquables dans le PDF (sommaire, URLs, références, métadonnées PDF).",
        snippet: "\\usepackage[colorlinks=true,linkcolor=blue]{hyperref}",
        example: "\\href{https://example.com}{Lien externe}",
        size_mb: 1.4,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "tcolorbox",
        category: "Mise en page",
        description: "Encadrés modernes colorés pour théorèmes, définitions, astuces et synthèses.",
        snippet: "\\usepackage[most]{tcolorbox}",
        example: "\\begin{tcolorbox}[title=Remarque]Contenu...\\end{tcolorbox}",
        size_mb: 6.2,
        engine_note: "Dépend de TikZ",
    },
    PkgSeed {
        name: "enumitem",
        category: "Mise en page",
        description: "Contrôle total des listes à puces et numérotées (espacement, style, reprise).",
        snippet: "\\usepackage{enumitem}",
        example: "\\begin{itemize}[noitemsep,topsep=2pt]\\item Un\\end{itemize}",
        size_mb: 0.3,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "booktabs",
        category: "Tableaux",
        description: "Tableaux professionnels de qualité publication (\\toprule, \\midrule, \\bottomrule).",
        snippet: "\\usepackage{booktabs}",
        example: "\\toprule Col A & Col B \\\\ \\midrule 1 & 2 \\\\ \\bottomrule",
        size_mb: 0.4,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "tabularx",
        category: "Tableaux",
        description: "Tableaux s'ajustant automatiquement à la largeur de page avec colonnes X.",
        snippet: "\\usepackage{tabularx}",
        example: "\\begin{tabularx}{\\linewidth}{lX}...\\end{tabularx}",
        size_mb: 0.3,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "multirow",
        category: "Tableaux",
        description: "Fusion verticale de cellules sur plusieurs lignes dans un tableau.",
        snippet: "\\usepackage{multirow}",
        example: "\\multirow{2}{*}{Cellule fusionnée}",
        size_mb: 0.2,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "babel",
        category: "Langues (FR / EN / AR)",
        description: "Césure, dates et libellés automatiques en français, anglais, etc.",
        snippet: "\\usepackage[french]{babel}",
        example: "\\selectlanguage{french}",
        size_mb: 8.6,
        engine_note: "pdfLaTeX / Tectonic",
    },
    PkgSeed {
        name: "polyglossia",
        category: "Langues (FR / EN / AR)",
        description: "Support multilingue moderne incluant l'Arabe RTL, le Français et l'Anglais.",
        snippet: "\\usepackage{polyglossia}\n\\setmainlanguage{french}",
        example: "\\setotherlanguage{arabic}",
        size_mb: 5.4,
        engine_note: "XeLaTeX / Tectonic",
    },
    PkgSeed {
        name: "fontspec",
        category: "Langues (FR / EN / AR)",
        description: "Utilisation directe des polices système TTF/OTF (indispensable pour l'Arabe Unicode).",
        snippet: "\\usepackage{fontspec}",
        example: "\\setmainfont{IBM Plex Sans}",
        size_mb: 3.1,
        engine_note: "XeLaTeX / LuaLaTeX / Tectonic",
    },
    PkgSeed {
        name: "listings",
        category: "Code & Algorithmes",
        description: "Coloration syntaxique de code source (Rust, Python, C++, SQL, JS...).",
        snippet: "\\usepackage{listings}",
        example: "\\begin{lstlisting}[language=Python]\nprint('Hello')\n\\end{lstlisting}",
        size_mb: 2.3,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "algorithm2e",
        category: "Code & Algorithmes",
        description: "Écriture élégante de pseudo-code et d'algorithmes numérotés.",
        snippet: "\\usepackage[ruled,vlined]{algorithm2e}",
        example: "\\KwIn{Données}\\KwOut{Résultat}",
        size_mb: 1.5,
        engine_note: "Tous moteurs",
    },
    PkgSeed {
        name: "biblatex",
        category: "Bibliographie",
        description: "Système moderne de gestion de bibliographies (.bib), styles IEEE, APA, MLA.",
        snippet: "\\usepackage[style=numeric]{biblatex}\n\\addbibresource{refs.bib}",
        example: "\\cite{knuth1984}\\printbibliography",
        size_mb: 7.8,
        engine_note: "Biber recommandé",
    },
];

fn dir_size_bytes(path: &Path, depth: u8) -> u64 {
    if depth > 4 || !path.is_dir() {
        return 0;
    }
    let mut sum = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    for ent in entries.flatten() {
        let p = ent.path();
        if let Ok(meta) = ent.metadata() {
            if meta.is_file() {
                sum = sum.saturating_add(meta.len());
            } else if meta.is_dir() {
                sum = sum.saturating_add(dir_size_bytes(&p, depth + 1));
            }
        }
    }
    sum
}

fn measure_local_tex_cache_mb() -> f64 {
    let mut total = 0u64;
    #[cfg(windows)]
    {
        if let Some(la) = std::env::var_os("LOCALAPPDATA") {
            let la_p = Path::new(&la);
            total =
                total.saturating_add(dir_size_bytes(&la_p.join("TectonicProject\\Tectonic"), 0));
            total = total.saturating_add(dir_size_bytes(&la_p.join("Tectonic"), 0));
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let hp = Path::new(&home);
            total = total.saturating_add(dir_size_bytes(&hp.join(".cache/Tectonic"), 0));
        }
    }
    ((total as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0
}

fn probe_installed_with_kpsewhich(kpse: &Path) -> HashSet<String> {
    let mut found = HashSet::new();
    let names: Vec<String> = CATALOG.iter().map(|p| format!("{}.sty", p.name)).collect();
    let mut cmd = Command::new(kpse);
    #[cfg(windows)]
    {
        cmd.creation_flags(0x08000000);
    }
    cmd.args(&names);
    let Ok(out) = cmd.output() else {
        return found;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            if let Some(stem) = Path::new(trimmed).file_stem().and_then(|s| s.to_str()) {
                found.insert(stem.to_ascii_lowercase());
            }
        }
    }
    found
}

pub fn build_latex_library_report(settings: &AppSettings) -> LatexLibraryReport {
    let status = super::detect_latex_status(settings);
    let kpse = resolve_binary(None, &["kpsewhich"]);
    let installed_set = if let Some(ref kp) = kpse {
        probe_installed_with_kpsewhich(kp)
    } else {
        HashSet::new()
    };
    let has_tectonic = status.tectonic_path.is_some();
    let package_manager = if resolve_binary(None, &["mpm"]).is_some() {
        Some("miktex".to_string())
    } else if resolve_binary(None, &["tlmgr"]).is_some() {
        Some("texlive".to_string())
    } else if has_tectonic {
        Some("tectonic".to_string())
    } else {
        None
    };

    let mut total_size = 0.0;
    let mut installed_count = 0usize;
    let packages: Vec<LatexPackageInfo> = CATALOG
        .iter()
        .map(|s| {
            total_size += s.size_mb;
            let inst = installed_set.contains(&s.name.to_ascii_lowercase())
                || (has_tectonic && s.name != "svg");
            if inst {
                installed_count += 1;
            }
            LatexPackageInfo {
                name: s.name.into(),
                category: s.category.into(),
                description: s.description.into(),
                snippet: s.snippet.into(),
                example: s.example.into(),
                size_mb: s.size_mb,
                installed: inst,
                engine_note: s.engine_note.into(),
            }
        })
        .collect();

    LatexLibraryReport {
        compiler_name: status.preferred,
        package_manager,
        kpsewhich_available: kpse.is_some(),
        local_cache_mb: measure_local_tex_cache_mb(),
        total_catalog_size_mb: (total_size * 10.0).round() / 10.0,
        installed_count,
        total_count: packages.len(),
        packages,
    }
}

fn validate_latex_pkg_name(name: &str) -> AppResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(AppError::Validation(format!(
            "Nom de paquet LaTeX invalide : '{name}'"
        )));
    }
    Ok(trimmed.to_string())
}

pub fn manage_latex_package(pkg_name: &str, install: bool) -> AppResult<String> {
    let safe_name = validate_latex_pkg_name(pkg_name)?;
    if let Some(mpm) = resolve_binary(None, &["mpm"]) {
        let mut cmd = Command::new(mpm);
        #[cfg(windows)]
        {
            cmd.creation_flags(0x08000000);
        }
        let flag = if install {
            format!("--install={safe_name}")
        } else {
            format!("--uninstall={safe_name}")
        };
        cmd.args(["--verbose", &flag]);
        let out = cmd
            .output()
            .map_err(|e| AppError::Processing(format!("lancement mpm échoué : {e}")))?;
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if !out.status.success() {
            return Err(AppError::Processing(format!(
                "Échec MiKTeX ({safe_name}) : {}",
                combined.trim().lines().last().unwrap_or("erreur inconnue")
            )));
        }
        return Ok(if install {
            format!("Paquet '{safe_name}' installé via MiKTeX (mpm).")
        } else {
            format!("Paquet '{safe_name}' supprimé via MiKTeX (mpm).")
        });
    }

    if let Some(tlmgr) = resolve_binary(None, &["tlmgr"]) {
        let mut cmd = Command::new(tlmgr);
        #[cfg(windows)]
        {
            cmd.creation_flags(0x08000000);
        }
        let action = if install { "install" } else { "remove" };
        cmd.args([action, &safe_name]);
        let out = cmd
            .output()
            .map_err(|e| AppError::Processing(format!("lancement tlmgr échoué : {e}")))?;
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if !out.status.success() {
            return Err(AppError::Processing(format!(
                "Échec TeX Live ({safe_name}) : {}",
                combined.trim().lines().last().unwrap_or("erreur inconnue")
            )));
        }
        return Ok(if install {
            format!("Paquet '{safe_name}' installé via TeX Live (tlmgr).")
        } else {
            format!("Paquet '{safe_name}' supprimé via TeX Live (tlmgr).")
        });
    }

    Err(AppError::MissingEngine {
        engine: "Gestionnaire de paquets LaTeX (MiKTeX mpm ou TeX Live tlmgr)".into(),
        install_hint: "winget install MiKTeX.MiKTeX  (Tectonic télécharge automatiquement les paquets à la compilation)".into(),
    })
}
