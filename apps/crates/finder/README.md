# Finder

Gestionnaire de fichiers au style macOS Tahoe pour Hyprland, écrit avec rust-glass.

Lancement : `cargo run --release -p finder [dossier] [--view icons|list|columns]`

Fonctions : vues icônes, liste et colonnes, onglets, aperçu rapide (Espace), miniatures XDG, corbeille XDG avec restauration, glisser-déposer, renommer, dupliquer, alias, informations, barre des chemins, barre d'état, volumes montés.

Raccourcis : Ctrl+T / Ctrl+W onglets, Ctrl+Maj+G aller au dossier, Ctrl+I informations, Ctrl+D dupliquer, Ctrl+L alias, Ctrl+Retour arrière corbeille, Ctrl+[ et Ctrl+] historique.

Installation : `fish apps/install.fish`

Limites connues : l'identifiant de fenêtre Wayland n'est pas configurable dans rust-glass 0.4.0.

Autres fonctions : recherche dans les sous-dossiers, gros fichiers, doublons, étiquettes, inspecteur (Ctrl+Maj+I), double vue (Ctrl+Maj+D, Ctrl+Droite copie et Ctrl+Maj+Droite déplace vers l'autre volet), transferts en arrière-plan, état Git, terminal, connexion à un serveur (Ctrl+Maj+K), archives.

Paquets utiles sur Arch : `glib2 gvfs gvfs-smb poppler ffmpeg git unzip xdg-utils udisks2`
