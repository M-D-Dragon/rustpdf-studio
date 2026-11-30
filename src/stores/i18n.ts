export type Lang = 'fr' | 'en';

const dict = {
  fr: {
    navStudio: 'Studio',
    navProcessing: 'Traitement',
    navWorkspace: 'Espace',
    home: 'Accueil',
    allTools: 'Tous les outils',
    pdf: 'PDF',
    video: 'Vidéo',
    audio: 'Audio',
    image: 'Images',
    office: 'Office',
    latex: 'LaTeX',
    batch: 'Traitement par lots',
    projects: 'Mes projets',
    history: 'Historique',
    settings: 'Paramètres',
    searchPlaceholder: 'Rechercher un outil, une action ou un projet...',
    localPill: 'Local',
    sqliteLocal: 'SQLite local',
    readyIdle: 'Prêt · File inactive',
    heroKicker: 'Traitement natif hors ligne · Zéro télémétrie',
    heroTitle: 'Atelier documentaire local, rapide et modulaire.',
    heroLead:
      'Chargez uniquement les moteurs dont vous avez besoin. Chaque outil fonctionne sur votre machine avec file de tâches bornée et historique SQLite.',
    fullCatalog: 'Catalogue complet',
    quickAccess: 'Accès rapides',
    workDomains: 'Domaines de travail',
    topTools: 'Outils principaux & les plus utilisés',
    searchResults: 'Résultats de recherche',
    recentFiles: 'Derniers fichiers traités',
    recentProjects: 'Projets récents',
    noRecentFiles: 'Aucun fichier traité pour le moment.',
    noRecentProjects: 'Aucun projet enregistré dans SQLite.',
  },
  en: {
    navStudio: 'Studio',
    navProcessing: 'Processing',
    navWorkspace: 'Workspace',
    home: 'Home',
    allTools: 'All Tools',
    pdf: 'PDF',
    video: 'Video',
    audio: 'Audio',
    image: 'Images',
    office: 'Office',
    latex: 'LaTeX',
    batch: 'Batch Queue',
    projects: 'My Projects',
    history: 'History',
    settings: 'Settings',
    searchPlaceholder: 'Search a tool, action, or project...',
    localPill: 'Local',
    sqliteLocal: 'Local SQLite',
    readyIdle: 'Ready · Queue idle',
    heroKicker: 'Native offline processing · Zero telemetry',
    heroTitle: 'Local, fast, and modular document studio.',
    heroLead:
      'Load only the engines you need. Every tool runs on your machine with a bounded async job queue and SQLite history.',
    fullCatalog: 'Full catalog',
    quickAccess: 'Quick access',
    workDomains: 'Work domains',
    topTools: 'Featured & most used tools',
    searchResults: 'Search results',
    recentFiles: 'Recently processed files',
    recentProjects: 'Recent projects',
    noRecentFiles: 'No processed files yet.',
    noRecentProjects: 'No projects saved in SQLite.',
  },
} as const;

export type I18nKey = keyof (typeof dict)['fr'];

export function tr(lang: string, key: I18nKey): string {
  const l: Lang = lang === 'en' ? 'en' : 'fr';
  return dict[l][key];
}
