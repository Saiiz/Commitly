import type { MessageKey } from './en';

export const fr: Record<MessageKey, string> = {
  'app.tagline': 'Comprenez vos modifications. Commitez en toute confiance.',

  'nav.label': 'Navigation principale',
  'nav.repositories': 'Dépôts',
  'nav.workspace': 'Modifications',
  'nav.settings': 'Réglages',

  'welcome.intro':
    'Ouvrez un dépôt Git pour examiner ce qui a changé et rédiger un message de commit clair.',
  'welcome.open': 'Ouvrir un dépôt',
  'welcome.opening': 'Ouverture du dépôt',
  'welcome.pickerTitle': 'Choisir un dépôt Git',
  'welcome.stepsTitle': 'Comment ça marche',
  'welcome.step1': 'Ouvrez un dépôt et examinez ses modifications',
  'welcome.step2': 'Choisissez un message suggéré, ou écrivez le vôtre',
  'welcome.step3': 'Confirmez le commit',
  'welcome.recentTitle': 'Dépôts récents',
  'welcome.recentOpen': 'Ouvrir {name}',
  'welcome.recentRemove': 'Retirer {name} des dépôts récents',
  'welcome.privacy':
    'Commitly fonctionne entièrement sur cet ordinateur. Il ne commite et ne pousse jamais sans votre confirmation.',

  'repo.branch': 'Branche',
  'repo.location': 'Emplacement',
  'repo.unborn': 'Aucun commit',
  'repo.unbornHint':
    'Ce dépôt n’a encore aucun commit. Votre premier commit créera la branche {branch}.',
  'repo.detached': 'HEAD détachée',
  'repo.detachedHint': 'HEAD pointe vers le commit {commit}, pas vers une branche.',
  'repo.refresh': 'Actualiser les modifications',
  'repo.refreshed': 'Dépôt actualisé',
  'repo.upstream': 'En avance sur {upstream} : {ahead}. En retard : {behind}.',
  'repo.operation.merge': 'Une fusion (merge) est en cours.',
  'repo.operation.rebase': 'Un rebase est en cours.',
  'repo.operation.applyMailbox': 'Des patchs sont en cours d’application (git am).',
  'repo.operation.cherryPick': 'Un cherry-pick est en cours.',
  'repo.operation.revert': 'Un revert est en cours.',
  'repo.operation.bisect': 'Une bissection (bisect) est en cours.',
  'repo.operationHint':
    'Commitly ne fait que lire ce dépôt. Terminez ou annulez l’opération avec Git.',
  'repo.filtersDisabled':
    'Par sécurité, Commitly n’exécute pas les filtres définis dans la configuration propre à ce dépôt ({filters}). Les fichiers qui les utilisent peuvent apparaître comme modifiés.',

  'workspace.changes': 'Modifications',
  'workspace.diff': 'Diff',
  'workspace.commit': 'Commit',
  'workspace.pending.commitTitle': 'Les messages de commit seront rédigés ici',
  'workspace.pending.commitBody':
    'Les suggestions et la création de commits arrivent dans les phases de développement suivantes.',

  'changes.listLabel': 'Fichiers modifiés',
  'changes.count': 'Modifications : {count}',
  'changes.section.conflicts': 'Conflits',
  'changes.section.staged': 'Indexées',
  'changes.section.unstaged': 'Non indexées',
  'changes.loading': 'Lecture des modifications…',
  'changes.cleanTitle': 'Aucune modification',
  'changes.cleanBody': 'Les fichiers de travail correspondent au dernier commit.',
  'changes.emptyTitle': 'Aucun fichier pour l’instant',
  'changes.emptyBody': 'Ajoutez des fichiers à ce dossier pour préparer le premier commit.',
  'changes.readError': 'Impossible de lire les modifications',
  'changes.retry': 'Réessayer',
  'changes.truncated':
    'Affichage des {shown} premières modifications sur {total}. Les conflits et les fichiers suivis passent en premier.',
  'changes.collapsed':
    'Il y a trop de fichiers non suivis pour les lister un par un : les nouveaux dossiers sont affichés sans leur contenu.',
  'changes.countsUnavailable': 'Le nombre de lignes n’est pas disponible pour ce dépôt.',
  'changes.escapedName':
    'Certains caractères de ce nom sont affichés sous forme de séquences d’échappement.',
  'changes.binary': 'Binaire',
  'changes.linesAdded': 'Lignes ajoutées : {count}',
  'changes.linesDeleted': 'Lignes supprimées : {count}',
  'changes.status.added': 'Ajouté',
  'changes.status.modified': 'Modifié',
  'changes.status.deleted': 'Supprimé',
  'changes.status.renamed': 'Renommé',
  'changes.status.copied': 'Copié',
  'changes.status.typeChanged': 'Type modifié',
  'changes.status.untracked': 'Non suivi',
  'changes.status.conflicted': 'Conflit',
  'details.emptyTitle': 'Sélectionnez un fichier',
  'details.emptyBody': 'Choisissez une modification dans la liste pour voir ce que Git en indique.',
  'details.root': 'Racine du dépôt',
  'details.change': 'Modification',
  'details.stagedChange': '{change}, indexé',
  'details.unstagedChange': '{change}, non indexé',
  'details.alsoStaged': 'Ce fichier a aussi des modifications indexées.',
  'details.alsoUnstaged': 'Ce fichier a aussi des modifications non indexées.',
  'details.previousPath': 'Chemin précédent',
  'details.similarity': 'Similarité',
  'details.lines': 'Lignes',
  'details.binary': 'Fichier binaire : pas de décompte de lignes.',
  'details.countsUnavailable': 'Non disponible',
  'details.untrackedLines': 'Non compté pour les fichiers non suivis.',
  'details.fileType': 'Type',
  'details.fileType.file': 'Fichier',
  'details.fileType.executable': 'Fichier exécutable',
  'details.fileType.symlink': 'Lien symbolique',
  'details.fileType.submodule': 'Sous-module',
  'details.submoduleCommit': 'Le sous-module pointe vers un autre commit que celui enregistré.',
  'details.submoduleOpaque':
    'Les modifications à l’intérieur d’un sous-module ne sont pas affichées : Commitly vérifie seulement vers quel commit il pointe.',
  'details.untrackedFolder': 'Dossier non suivi. Son contenu n’est pas listé.',
  'details.conflict.bothDeleted': 'Les deux côtés ont supprimé ce fichier.',
  'details.conflict.addedByUs':
    'Ajouté sur cette branche, alors que l’autre côté n’en a aucune version.',
  'details.conflict.deletedByThem': 'Modifié sur cette branche et supprimé de l’autre côté.',
  'details.conflict.addedByThem':
    'Ajouté de l’autre côté, alors que cette branche n’en a aucune version.',
  'details.conflict.deletedByUs': 'Supprimé sur cette branche et modifié de l’autre côté.',
  'details.conflict.bothAdded': 'Les deux côtés ont ajouté une version différente de ce fichier.',
  'details.conflict.bothModified': 'Les deux côtés ont modifié ce fichier.',
  'details.escaped':
    'Certains caractères de ce nom ne peuvent pas être affichés tels quels. Ils apparaissent sous forme de séquences d’échappement, comme \\n pour un saut de ligne, afin qu’aucun nom ne puisse se faire passer pour un autre.',
  'details.diffLater': 'Le diff ligne par ligne n’est pas encore disponible dans cette version.',

  'settings.title': 'Réglages',
  'settings.autosave': 'Les modifications sont enregistrées automatiquement.',
  'settings.appearance': 'Apparence',
  'settings.theme': 'Thème',
  'settings.themeHint':
    'Système suit la préférence claire ou sombre de votre système d’exploitation.',
  'settings.theme.system': 'Système',
  'settings.theme.light': 'Clair',
  'settings.theme.dark': 'Sombre',
  'settings.darkVariant': 'Thème sombre',
  'settings.darkVariantHint': 'Utilisé dès que le thème sombre est actif.',
  'settings.variant.anthracite': 'Anthracite',
  'settings.variant.anthraciteHint': 'Graphite doux, par défaut',
  'settings.variant.midnight': 'Midnight',
  'settings.variant.midnightHint': 'Bleu profond pour le travail de nuit',
  'settings.variant.oled': 'OLED',
  'settings.variant.oledHint': 'Noir pur pour les écrans OLED',
  'settings.language': 'Langue',
  'settings.interfaceLanguage': 'Langue de l’interface',
  'settings.commitLanguage': 'Langue des messages de commit',
  'settings.commitLanguageHint':
    'Les messages suggérés sont rédigés dans cette langue, quelle que soit celle de l’interface.',
  'settings.commits': 'Messages de commit',
  'settings.convention': 'Convention par défaut',
  'settings.convention.conventional': 'Conventional Commits',
  'settings.convention.simple': 'Simple',
  'settings.conventionHint': 'Conventional Commits préfixe le sujet par un type et une portée.',
  'settings.style': 'Style par défaut',
  'settings.style.short': 'Court',
  'settings.style.standard': 'Standard',
  'settings.style.detailed': 'Détaillé',
  'settings.styleHint':
    'Court garde une seule ligne de sujet. Détaillé ajoute un corps qui liste chaque modification.',
  'settings.preferencesNote':
    'Ces valeurs par défaut s’appliquent lors de la génération des suggestions de commit.',
  'settings.about': 'À propos',
  'settings.version': 'Version',
  'settings.engine': 'Moteur de messages',
  'settings.engineValue':
    'Règles locales. Aucun modèle d’IA n’est connecté et votre code ne quitte jamais cet ordinateur.',
  'settings.license': 'Licence',
  'settings.source': 'Code source',

  'error.title': 'Impossible d’ouvrir ce dossier',
  'error.details': 'Détails techniques',
  'error.dismiss': 'Fermer',
  'error.closedTitle': 'Ce dépôt a été fermé',
  'error.removeRecent': 'Retirer de la liste',
  'error.invalid_path': 'Ce chemin est inutilisable. Choisissez un dossier de cet ordinateur.',
  'error.path_not_found': 'Ce dossier n’existe plus. Il a peut-être été déplacé ou supprimé.',
  'error.not_a_directory': 'Ce chemin est un fichier. Choisissez le dossier d’un dépôt Git.',
  'error.not_a_repository':
    'Ce dossier n’est pas un dépôt Git. Choisissez un dossier qui contient un répertoire .git, ou lancez d’abord git init dedans.',
  'error.bare_repository':
    'Ce dépôt est un dépôt nu (bare) : il n’a pas de fichiers de travail à commiter. Ouvrez plutôt un clone classique.',
  'error.unsafe_repository':
    'Git refuse d’ouvrir ce dossier car il appartient à un autre utilisateur. Si vous lui faites confiance, ajoutez-le à safe.directory dans votre configuration Git.',
  'error.worktree_outside_repository':
    'La configuration de ce dépôt place ses fichiers de travail hors de son dossier (core.worktree). Commitly ne l’ouvre pas, afin de ne lire aucun fichier extérieur au dépôt.',
  'error.unsafe_configuration':
    'La configuration de ce dépôt déclare un filtre, un protocole ou un réglage Git LFS (lfs.extension, lfs.storage) que Commitly ne peut pas désactiver sans risque. Vérifiez .git/config.',
  'error.git_not_found':
    'Git n’est pas installé ou n’est pas dans votre PATH. Installez Git, puis relancez Commitly.',
  'error.git_version_unsupported':
    'Commitly nécessite Git 2.26 ou une version plus récente. Mettez Git à jour, puis relancez Commitly.',
  'error.git_timeout': 'Git a mis trop de temps à répondre. Réessayez.',
  'error.git_failed': 'Git a renvoyé une erreur.',
  'error.output_too_large': 'Git a renvoyé plus de données que Commitly ne peut en afficher.',
  'error.network_blocked':
    'Git avait besoin de télécharger des données depuis un dépôt distant. Commitly ne se connecte jamais au réseau pour lire un dépôt.',
  'error.repository_unavailable':
    'Ce dépôt n’est plus disponible. Il a peut-être été déplacé ou supprimé, ou n’est plus un dépôt Git.',
  'error.no_repository_open': 'Aucun dépôt n’est ouvert. Ouvrez d’abord un dépôt.',
  'error.io': 'Le système de fichiers a renvoyé une erreur.',
  'error.internal': 'Une erreur interne s’est produite dans Commitly.',
  'error.ipc_unavailable':
    'Le moteur de bureau de Commitly n’est pas disponible. Lancez l’application avec npm run tauri dev.',

  'shortcut.label': 'Raccourci : {keys}',
};
