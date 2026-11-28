use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LatexTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub source: &'static str,
}

pub fn builtin_templates() -> Vec<LatexTemplate> {
    vec![
        LatexTemplate {
            id: "article",
            name: "Article",
            category: "Académique",
            description: "Article scientifique structuré avec résumé et bibliographie.",
            source: r#"\documentclass[11pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{amsmath,amssymb,geometry}
\geometry{margin=2.5cm}

\title{Analyse de systèmes locaux haute performance en Rust}
\author{Équipe RustPDF Studio}
\date{\today}

\begin{document}
\maketitle

\begin{abstract}
Cet article présente une architecture modulaire locale pour le traitement documentaire sécurisé.
\end{abstract}

\section{Introduction}
Le traitement local garantit confidentialité, réactivité et disponibilité hors ligne.

\section{Méthodologie}
\begin{itemize}
  \item Isolation des processus externes sans shell.
  \item Gestion mémoire bornée par file de tâches asynchrone.
\end{itemize}

\section{Conclusion}
L'architecture vérifiée répond aux exigences de sûreté et de performance.
\end{document}
"#,
        },
        LatexTemplate {
            id: "rapport",
            name: "Rapport",
            category: "Professionnel",
            description: "Rapport technique avec page de garde et table des matières.",
            source: r#"\documentclass[11pt,a4paper]{report}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{geometry}
\geometry{margin=2.5cm}

\title{Rapport Technique Trimestriel}
\author{Direction Technique}
\date{\today}

\begin{document}
\maketitle
\tableofcontents

\chapter{Synthèse exécutive}
Présentation des résultats opérationnels et des métriques clés du trimestre.

\chapter{Architecture et sécurité}
Revue des contrôles de validation des chemins et de la gestion des fichiers temporaires.
\end{document}
"#,
        },
        LatexTemplate {
            id: "cv",
            name: "CV",
            category: "Carrière",
            description: "Curriculum Vitae moderne, structuré et compact.",
            source: r#"\documentclass[10pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{geometry,enumitem}
\geometry{margin=1.8cm}
\pagestyle{empty}

\begin{document}
{\LARGE \textbf{Camille Laurent}} \\
Ingénieure Systèmes Rust \& Applications Bureau \\
camille@exemple.fr \quad|\quad Paris, France

\section*{Expérience}
\textbf{Architecte Rust / Tauri} — Studio Documentaire \hfill 2024 -- Présent
\begin{itemize}[leftmargin=1.2em]
  \item Conception d'un moteur PDF natif et d'une interface Svelte 5 hors ligne.
\end{itemize}

\section*{Compétences}
Rust, Tauri 2, SQLite, TypeScript, Svelte, FFmpeg, Sécurité applicative.
\end{document}
"#,
        },
        LatexTemplate {
            id: "lettre",
            name: "Lettre",
            category: "Correspondance",
            description: "Courrier formel prêt à signer.",
            source: r#"\documentclass[11pt,a4paper]{letter}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\signature{Camille Laurent}
\address{12 rue des Archives \\ 75003 Paris}

\begin{document}
\begin{letter}{Madame, Monsieur le Directeur \\ 48 avenue de la République}
\opening{Madame, Monsieur,}

Veuillez trouver ci-joint le dossier technique complet relatif à notre proposition d'architecture locale.

Nous restons à votre disposition pour tout échange complémentaire.

\closing{Je vous prie d'agréer l'expression de mes salutations distinguées.}
\end{letter}
\end{document}
"#,
        },
        LatexTemplate {
            id: "beamer",
            name: "Présentation Beamer",
            category: "Présentation",
            description: "Diaporama Beamer structuré par diapositives.",
            source: r#"\documentclass{beamer}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usetheme{Madrid}

\title{RustPDF Studio}
\subtitle{Architecture modulaire \& sécurité locale}
\author{Équipe Ingénierie}
\date{\today}

\begin{document}
\frame{\titlepage}

\begin{frame}{Objectifs clés}
\begin{itemize}
  \item 100\% local et hors ligne
  \item Chargement paresseux des modules
  \item File de tâches bornée avec annulation
\end{itemize}
\end{frame}

\begin{frame}{Chaîne de traitement}
Pipeline Rust natif (\texttt{lopdf}, \texttt{hayro}, \texttt{image}) complété par FFmpeg et LaTeX isolé.
\end{frame}
\end{document}
"#,
        },
        LatexTemplate {
            id: "facture",
            name: "Facture",
            category: "Gestion",
            description: "Facture claire avec tableau de prestations et totaux.",
            source: r#"\documentclass[11pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{geometry,booktabs}
\geometry{margin=2cm}
\pagestyle{empty}

\begin{document}
\section*{FACTURE N° 2026-042}
\textbf{Émetteur :} Studio RustPDF SAS \hfill \textbf{Date :} \today \\
\textbf{Client :} Entreprise Exemple

\vspace{1em}
\begin{tabular}{lrrr}
\toprule
Prestation & Quantité & Prix HT & Total HT \\
\midrule
Audit architecture Rust & 2 j & 850,00 \texteuro & 1\,700,00 \texteuro \\
Développement module PDF & 3 j & 800,00 \texteuro & 2\,400,00 \texteuro \\
\midrule
\multicolumn{3}{r}{\textbf{Total TTC (TVA 20\%)}} & \textbf{4\,920,00 \texteuro} \\
\bottomrule
\end{tabular}
\end{document}
"#,
        },
        LatexTemplate {
            id: "these",
            name: "Thèse",
            category: "Académique",
            description: "Canevas de mémoire ou thèse multi-chapitres.",
            source: r#"\documentclass[12pt,a4paper,twoside]{book}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{geometry}
\geometry{margin=2.5cm}

\title{Sûreté et Performance dans les Outils Documentaires Locaux}
\author{Doctorant(e)}
\date{2026}

\begin{document}
\frontmatter
\maketitle
\tableofcontents

\mainmatter
\chapter{État de l'art}
Revue critique des moteurs de rendu et de manipulation PDF.

\chapter{Contributions}
Architecture isolée et gestion déterministe de la mémoire.
\end{document}
"#,
        },
        LatexTemplate {
            id: "exercices",
            name: "Exercices",
            category: "Éducation",
            description: "Feuille d'exercices numérotés avec énoncés mathématiques.",
            source: r#"\documentclass[11pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{amsmath,amssymb,geometry}
\geometry{margin=2cm}

\begin{document}
\section*{Feuille d'exercices — Algèbre linéaire}

\textbf{Exercice 1.} Soit $A \in \mathcal{M}_n(\mathbb{R})$ telle que $A^2 = I_n$. Montrer que $A$ est inversible et diagonalisable.

\vspace{1em}
\textbf{Exercice 2.} Calculer le déterminant de la matrice de Vandermonde d'ordre 3.
\end{document}
"#,
        },
        LatexTemplate {
            id: "cours",
            name: "Cours",
            category: "Éducation",
            description: "Support de cours avec définitions, théorèmes et exemples.",
            source: r#"\documentclass[11pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{amsmath,amsthm,geometry}
\geometry{margin=2.2cm}
\newtheorem{definition}{Définition}
\newtheorem{theoreme}{Théorème}

\title{Cours : Programmation Concurrente Sûre}
\date{\today}

\begin{document}
\maketitle

\section{Propriétés d'ownership}
\begin{definition}
Chaque valeur en Rust possède un unique propriétaire à tout instant.
\end{definition}

\begin{theoreme}
L'absence de data races est garantie statiquement à la compilation en Rust sûr.
\end{theoreme}
\end{document}
"#,
        },
        LatexTemplate {
            id: "contrat",
            name: "Contrat",
            category: "Juridique",
            description: "Contrat de prestation structuré par articles et signatures.",
            source: r#"\documentclass[11pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{geometry}
\geometry{margin=2.5cm}

\begin{document}
\begin{center}
{\Large \textbf{CONTRAT DE PRESTATION DE SERVICES}}
\end{center}

\section*{Article 1 — Objet}
Le présent contrat définit les modalités de réalisation d'une suite logicielle locale.

\section*{Article 2 — Confidentialité}
Aucun document traité localement ne fait l'objet de transmission externe sans accord explicite.

\vspace{2em}
\noindent Fait à Paris, le \today. \\[2em]
Signature du Prestataire \hfill Signature du Client
\end{document}
"#,
        },
        LatexTemplate {
            id: "poster",
            name: "Poster",
            category: "Présentation",
            description: "Poster scientifique grand format structuré en blocs.",
            source: r#"\documentclass[a4paper,landscape]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{geometry,multicol}
\geometry{margin=1.5cm}
\pagestyle{empty}

\begin{document}
\begin{center}
{\Huge \textbf{RustPDF Studio — Architecture Locale}} \\[0.5em]
{\large Traitement documentaire modulaire et sécurisé}
\end{center}

\begin{multicols}{3}
\section*{1. Contexte}
Protéger la confidentialité tout en offrant une interface moderne.

\section*{2. Architecture}
Rust + Tauri 2 + Svelte 5 + SQLite WAL.

\section*{3. Résultats}
Démarrage instantané grâce au chargement paresseux.
\end{multicols}
\end{document}
"#,
        },
        LatexTemplate {
            id: "plaquette",
            name: "Plaquette",
            category: "Communication",
            description: "Plaquette de présentation produit claire et commerciale.",
            source: r#"\documentclass[11pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage[french]{babel}
\usepackage{geometry}
\geometry{margin=2cm}
\pagestyle{empty}

\begin{document}
{\Huge \textbf{RustPDF Studio}} \\[0.4em]
\textit{La suite bureautique et média locale nouvelle génération.}

\section*{Points forts}
\begin{itemize}
  \item \textbf{Confidentialité} : vos fichiers restent sur votre poste.
  \item \textbf{Rapidité} : moteurs Rust natifs sans latence serveur.
  \item \textbf{Modularité} : PDF, Images, Audio/Vidéo, Office et LaTeX réunis.
\end{itemize}
\end{document}
"#,
        },
    ]
}
